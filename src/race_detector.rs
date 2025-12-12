use std::cmp;
use std::collections::HashMap;
use std::option::Option;
use std::sync::Mutex;

use crate::thread::Thread;
use crate::vector_clock::{Epoch, ThreadID, VectorClock};

type Addr = usize;

// State for locks that are being tracked
#[derive(Debug)]
struct Lock {
    vclock: VectorClock,
}

impl Lock {
    fn new() -> Self {
        Self {
            vclock: VectorClock::new(),
        }
    }

    fn acquire(&mut self, thread: &mut Thread) {
        thread.vclock.join(&self.vclock);
    }

    fn release(&mut self, thread: &mut Thread) {
        self.vclock = thread.vclock.clone();
        thread.vclock.incr(thread.id);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadAndEpoch {
    thread_id: ThreadID,
    epoch: Epoch,
}

impl ThreadAndEpoch {
    pub fn new(thread: &Thread) -> Self {
        Self {
            thread_id: thread.id,
            epoch: thread.epoch(),
        }
    }
}

// Metadata about a read or write of a variable
#[derive(Debug, PartialEq)]
pub enum Access {
    Read(ThreadAndEpoch),
    Write(ThreadAndEpoch),
}

impl Access {
    pub fn new_read(thread: &Thread) -> Access {
        Access::Read(ThreadAndEpoch::new(thread))
    }

    pub fn new_write(thread: &Thread) -> Access {
        Access::Write(ThreadAndEpoch::new(thread))
    }

    pub fn kind_str(&self) -> &'static str {
        match self {
            Access::Read(_) => "read",
            Access::Write(_) => "write",
        }
    }
}

const MAX_VAR_READS: usize = 4;

// State for variables that are being tracked
struct Var {
    last_write: Option<ThreadAndEpoch>,
    // A circular buffer of the last MAX_VAR_READS reads
    reads: [ThreadAndEpoch; MAX_VAR_READS],
    // The number of items in reads
    num_reads: usize,
    // The location in reads that will be overwritten when a new read is added
    // and the vector is full.
    evict_idx: usize,
}

impl Var {
    fn new() -> Self {
        Self {
            last_write: None,
            reads: [ThreadAndEpoch {
                thread_id: 0,
                epoch: 0,
            }; MAX_VAR_READS],
            num_reads: 0,
            evict_idx: 0,
        }
    }

    fn add_read(&mut self, thread: &Thread) {
        self.reads[self.evict_idx] = ThreadAndEpoch::new(thread);
        self.num_reads = cmp::min(self.num_reads + 1, MAX_VAR_READS);
        self.evict_idx = (self.evict_idx + 1) % MAX_VAR_READS;
    }

    // Get the read at offset idx, where an idx of 0 get the most recent read
    // and MAX_VAR_READS - 1 returns the oldest read.
    fn get_read(&self, idx: usize) -> Option<ThreadAndEpoch> {
        if idx >= self.num_reads {
            return None;
        }
        let idx = self.evict_idx.wrapping_sub(idx).wrapping_sub(1) % MAX_VAR_READS;
        Some(self.reads[idx])
    }

    fn iter_reads<'a>(&'a self) -> VarReadIterator<'a> {
        VarReadIterator::new(self)
    }
}

// Iterator over a Var's reads, from newest to oldest
struct VarReadIterator<'a> {
    var: &'a Var,
    // Current index into reads
    idx: usize,
}

impl<'a> VarReadIterator<'a> {
    fn new(var: &'a Var) -> Self {
        VarReadIterator { var: var, idx: 0 }
    }
}

impl<'a> Iterator for VarReadIterator<'a> {
    type Item = ThreadAndEpoch;

    fn next(&mut self) -> Option<Self::Item> {
        let idx = self.idx;
        self.idx += 1;
        self.var.get_read(idx)
    }
}

// RaceDetector reports reads and writes to shared data from different threads
// that are not protected by the same lock.
//
// Internally, we use vector clocks to establish an ordering on reads and
// writes. The system comprises threads, locks, and "variables" (shared state
// represented as an address), each with their own state:
//
//   - Each thread has a unique ID, an epoch (logical time), and a vector clock.
//     The vector clock contains (thread ID, epoch) pairs, representing the most
//     recent epoch known for each thread ID in the clock.
//   - Each lock has a vector clock.
//   - Each variable stores the thread ID and epoch of the last writer as well
//     as the thread ID and epoch of the last N readers.
//
// Per-entity state is updated on lock acquition/release or variable read/write:
//
//   - When a lock is acquired, the vector clock of the acquiring thread is
//     joined with the vector clock of the lock.
//   - When a lock is released, the vector clock of the lock is set to the vector
//     clock of the releasing thread.
//   - When a variable is read, we check that the last write "happens before"
//     the read and update the last N reads.
//   - When a variable is written, we check that last write and the last N reads
//     all "happen before" the write and update the last write.
//
// This algorithm is outlined in more detail in the following papers:
//
//   - "FastTrack: Efficient and Precise Dynamic Race Detection"
//   - "Dynamic Race Detection for C++11"
pub struct RaceDetector {
    // State for Python lock objects we're tracking
    // TODO: This will scale poorly.
    locks: Mutex<HashMap<Addr, Lock>>,

    // State for "variables" (e.g. lists, dicts) that we monitor for races
    // TODO: This will scale poorly.
    vars: Mutex<HashMap<Addr, Var>>,
}

impl RaceDetector {
    pub fn new() -> Self {
        Self {
            locks: Mutex::new(HashMap::new()),
            vars: Mutex::new(HashMap::new()),
        }
    }

    fn map_var<F, T>(&self, vaddr: Addr, mut f: F) -> T
    where
        F: FnMut(&mut Var) -> T,
    {
        let mut var_map = self.vars.lock().unwrap();
        let var = var_map.entry(vaddr).or_insert_with(|| Var::new());
        f(var)
    }

    // Handle a read of vaddr by thread.
    //
    // Returns Some(Access) when a race is detected (though the returned access
    // will always be a write).
    pub fn handle_read(&self, thread: &Thread, vaddr: Addr) -> Option<Access> {
        self.map_var(vaddr, |var| {
            var.add_read(thread);
            // Check for a write-read race
            var.last_write
                .as_ref()
                .filter(|last_write| {
                    last_write.epoch > thread.vclock.get_epoch(last_write.thread_id)
                })
                .map(|last_write| Access::Write(last_write.clone()))
        })
    }

    // Handle a write to vaddr by thread
    //
    // Returns Some(Access) when a race is detected.
    pub fn handle_write(&self, thread: &Thread, vaddr: Addr) -> Option<Access> {
        self.map_var(vaddr, |var| {
            let acc = ThreadAndEpoch {
                thread_id: thread.id,
                epoch: thread.epoch(),
            };
            let maybe_last_write = var.last_write.replace(acc);

            // Check for a write-write race
            if let Some(last_write) = maybe_last_write {
                if !(last_write.epoch <= thread.vclock.get_epoch(last_write.thread_id)) {
                    return Some(Access::Write(last_write));
                }
            }

            // Check for a read-write race
            for read in var.iter_reads() {
                if !(read.epoch <= thread.vclock.get_epoch(read.thread_id)) {
                    return Some(Access::Read(read.clone()));
                }
            }

            None
        })
    }

    fn map_lock<F, T>(&self, laddr: Addr, mut f: F) -> T
    where
        F: FnMut(&mut Lock) -> T,
    {
        let mut lock_map = self.locks.lock().unwrap();
        let lock = lock_map.entry(laddr).or_insert_with(|| Lock::new());
        f(lock)
    }

    // Handle a lock of of laddr by thread
    pub fn handle_lock(&self, thread: &mut Thread, laddr: Addr) {
        self.map_lock(laddr, |lock| lock.acquire(thread));
    }

    // Handle an unlock of laddr by thread
    pub fn handle_unlock(&self, thread: &mut Thread, laddr: Addr) {
        self.map_lock(laddr, |lock| lock.release(thread));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! with_lock {
        ( $lock_addr:ident, $race_detector:ident, $thread:ident, $expr:expr ) => {{
            $race_detector.handle_lock(&mut $thread, $lock_addr);
            let result = $expr;
            $race_detector.handle_unlock(&mut $thread, $lock_addr);
            result
        }};
    }

    #[test]
    fn test_write_write_race() {
        let t0 = Thread::new(100);
        let t1 = Thread::new(200);
        let rd = RaceDetector::new();
        let vaddr = 0;

        let res = rd.handle_write(&t0, vaddr);
        assert!(res.is_none());

        let res = rd.handle_write(&t1, vaddr);
        let racing_access = res.expect("No racing access!");
        assert_eq!(racing_access, Access::new_write(&t0));
    }

    #[test]
    fn test_write_read_race() {
        let t0 = Thread::new(100);
        let t1 = Thread::new(200);
        let rd = RaceDetector::new();
        let vaddr = 0;

        let res = rd.handle_write(&t0, vaddr);
        assert!(res.is_none());

        let res = rd.handle_read(&t1, vaddr);
        let racing_access = res.expect("No racing access!");
        assert_eq!(racing_access, Access::new_write(&t0));
    }

    #[test]
    fn test_read_write_race() {
        let t0 = Thread::new(100);
        let t1 = Thread::new(200);
        let rd = RaceDetector::new();
        let vaddr = 0;

        let res = rd.handle_read(&t0, vaddr);
        assert!(res.is_none());

        let res = rd.handle_write(&t1, vaddr);
        let racing_access = res.expect("No racing access!");
        assert_eq!(racing_access, Access::new_read(&t0));
    }

    #[test]
    fn test_multi_read_write_race() {
        let mut t0 = Thread::new(100);
        let mut t1 = Thread::new(200);
        let mut t2 = Thread::new(300);
        let mut t3 = Thread::new(400);
        let mut t4 = Thread::new(500);
        let rd = RaceDetector::new();
        let vaddr = 0;
        let laddr = 1;

        with_lock![laddr, rd, t0, {
            let res = rd.handle_read(&t0, vaddr);
            assert!(res.is_none());
        }];

        with_lock![laddr, rd, t1, {
            let res = rd.handle_read(&t1, vaddr);
            assert!(res.is_none());
        }];

        with_lock![laddr, rd, t2, {
            let res = rd.handle_read(&t2, vaddr);
            assert!(res.is_none());
        }];

        let res = rd.handle_read(&t3, vaddr);
        assert!(res.is_none());

        with_lock![laddr, rd, t4, {
            let res = rd.handle_write(&t4, vaddr);
            let racing_access = res.expect("No racing access!");
            assert_eq!(racing_access, Access::new_read(&t3));
        }];

        with_lock![laddr, rd, t0, {
            let res = rd.handle_read(&t0, vaddr);
            assert!(res.is_none());
        }];

        with_lock![laddr, rd, t0, {
            let res = rd.handle_read(&t0, vaddr);
            assert!(res.is_none());
        }];

        with_lock![laddr, rd, t0, {
            let res = rd.handle_read(&t0, vaddr);
            assert!(res.is_none());
        }];

        rd.handle_read(&t2, vaddr);

        with_lock![laddr, rd, t3, {
            let res = rd.handle_write(&t3, vaddr);
            let racing_access = res.expect("No racing access!");
            assert_eq!(racing_access, Access::new_read(&t2));
        }];
    }

    #[test]
    fn test_ordered_write_write() {
        let mut t0 = Thread::new(100);
        let mut t1 = Thread::new(200);
        let rd = RaceDetector::new();
        let vaddr = 0;
        let laddr = 1;

        with_lock![laddr, rd, t0, {
            let res = rd.handle_write(&t0, vaddr);
            assert!(res.is_none());
        }];

        with_lock![laddr, rd, t1, {
            let res = rd.handle_write(&t1, vaddr);
            assert!(res.is_none());
        }];
    }

    #[test]
    fn test_ordered_write_read() {
        let mut t0 = Thread::new(100);
        let mut t1 = Thread::new(200);
        let rd = RaceDetector::new();
        let vaddr = 0;
        let laddr = 1;

        with_lock![laddr, rd, t0, {
            let res = rd.handle_write(&t0, vaddr);
            assert!(res.is_none());
        }];

        with_lock![laddr, rd, t1, {
            let res = rd.handle_read(&t1, vaddr);
            assert!(res.is_none());
        }];
    }

    #[test]
    fn test_ordered_read_write() {
        let mut t0 = Thread::new(100);
        let mut t1 = Thread::new(200);
        let rd = RaceDetector::new();
        let vaddr = 0;
        let laddr = 1;

        with_lock![laddr, rd, t0, {
            let res = rd.handle_read(&t0, vaddr);
            assert!(res.is_none());
        }];

        with_lock![laddr, rd, t1, {
            let res = rd.handle_write(&t1, vaddr);
            assert!(res.is_none());
        }];
    }

    #[test]
    fn test_var() {
        let mut var = Var::new();

        // Out of bound accesses should return None
        for i in 0..MAX_VAR_READS {
            assert!(var.get_read(i).is_none());
        }
        assert!(var.get_read(MAX_VAR_READS * 10).is_none());

        // We should be able to retrieve any reads we add
        let mut thread = Thread::new(123);
        var.add_read(&thread);
        assert_eq!(var.get_read(0).unwrap(), ThreadAndEpoch::new(&thread));

        // We should overwrite old reads once the buffer is full
        let mut accs: Vec<ThreadAndEpoch> = Vec::new();
        for _ in 0..MAX_VAR_READS {
            thread.incr_epoch();
            var.add_read(&thread);
            accs.push(ThreadAndEpoch::new(&thread));
        }
        accs.reverse();
        for i in 0..MAX_VAR_READS {
            assert_eq!(accs[i], var.get_read(i).unwrap());
        }

        // Iterate over reads
        for (i, read) in var.iter_reads().enumerate() {
            assert_eq!(accs[i], read);
        }
    }
}
