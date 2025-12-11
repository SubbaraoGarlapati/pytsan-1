use crate::vector_clock::{Epoch, ThreadID, VectorClock};

#[derive(Debug)]
pub struct Thread {
    pub id: ThreadID,
    pub vclock: VectorClock,
}

impl Thread {
    pub fn new(id: ThreadID) -> Self {
        let mut thread = Self {
            id: id,
            vclock: VectorClock::new(),
        };
        // Threads start with an epoch of 1 so that we can detect races that
        // occur between threads that have never performed an action that
        // increments their epoch.
        //
        // Consider a write-write race between threads A and B where we do not
        // increment epochs on thread creation:
        //
        // 1. VC(A) == V(B) == {A: 0, B: 0}
        // 2. A writes to V: V.last_write = A:0
        // 3. B writes to V: V.last_write (A:0) <= VC(B, A) (A:0) so this is
        //    not reported as a race.
        //
        // Now, consider the same scenario, except that we increment epochs on
        // thread creation:
        //
        // 1. VC(A) == {A:1, B:0}; VC(B) == {A:0, B:1}
        // 2. A writes to V: V.last_write = A:1
        // 3. B writes to V: V.last_write (A:1) > VC(B, A) (A:0) so this is
        //    reported as a race.
        thread.vclock.incr(id);
        thread
    }

    pub fn epoch(&self) -> Epoch {
        return self.vclock.get_epoch(self.id);
    }

    pub fn incr_epoch(&mut self) {
        self.vclock.incr(self.id)
    }
}
