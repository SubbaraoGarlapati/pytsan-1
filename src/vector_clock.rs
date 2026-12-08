// Copyright (c) Meta Platforms, Inc. and affiliates.

use std::cmp;
use std::collections::HashMap;

// A unique, per-thread identifier
pub type ThreadID = u32;

// A logical timestamp within a thread
pub type Epoch = u64;

#[derive(Clone, Debug)]
pub struct VectorClock {
    epochs: HashMap<ThreadID, Epoch>,
}

impl VectorClock {
    pub fn new() -> VectorClock {
        VectorClock {
            epochs: HashMap::new(),
        }
    }

    // Increment the epoch for the given thread id.
    pub fn incr(&mut self, thread_id: ThreadID) {
        self.epochs
            .entry(thread_id)
            .and_modify(|epoch| *epoch += 1)
            .or_insert(1);
    }

    // Set the epoch for the given thread id.
    pub fn set_epoch(&mut self, thread_id: ThreadID, epoch: Epoch) {
        self.epochs.insert(thread_id, epoch);
    }

    // Return the epoch for the given thread id.
    //
    // Returns the default value (0) for missing thread ids.
    pub fn get_epoch(&self, thread_id: ThreadID) -> Epoch {
        self.epochs.get(&thread_id).copied().unwrap_or_default()
    }

    // Integrate the epochs from the other clock into ourself.
    pub fn join(&mut self, other: &VectorClock) {
        for (thread_id, other_epoch) in &other.epochs {
            self.epochs
                .entry(*thread_id)
                .and_modify(|epoch| *epoch = cmp::max(*epoch, *other_epoch))
                .or_insert(*other_epoch);
        }
    }

    // Provides the happens-before relation.
    //
    // Given two vector clocks A and B, A happens-before B iff:
    //
    //   1. For every t in A, A[t] <= B[t]
    //   2. There exists some t in A s.t. A[t] < B[t]
    //
    // Threads that are missing have an implicit epoch of 0.
    pub fn happens_before(&self, other: &VectorClock) -> bool {
        let mut have_earlier_epoch = false;
        for (thread_id, epoch) in &self.epochs {
            let other_epoch = other.get_epoch(*thread_id);
            if *epoch > other_epoch {
                return false;
            }
            have_earlier_epoch |= *epoch < other_epoch;
        }

        if have_earlier_epoch {
            return true;
        }

        // Check thread ids that are present in other but not in self
        for (thread_id, epoch) in &other.epochs {
            // Any thread that is present in other but missing from self
            // already satisfies A[t] <= B[t]: missing threads have an epoch of
            // 0.
            if self.get_epoch(*thread_id) < *epoch {
                return true;
            }
        }

        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_happens_before() {
        let mut a = VectorClock::new();
        let mut b = VectorClock::new();

        // a = {0: 1, 1: 0}
        // b = {0: 0, 1: 1}
        a.incr(0);
        b.incr(1);
        assert!(!a.happens_before(&b));
        assert!(!b.happens_before(&a));

        // Need at least one thread for which logical time in one clock is
        // strictly less than the other
        // a = {0: 1, 1: 0}
        // b = {0: 1, 1: 1}
        b.incr(0);
        assert!(a.happens_before(&b));
        assert!(!b.happens_before(&a));

        // a = {0: 1, 1: 1}
        // b = {0: 1, 1: 1}
        a.incr(1);
        assert!(!a.happens_before(&b));
        assert!(!b.happens_before(&a));
    }

    #[test]
    fn test_join() {
        let mut a = VectorClock::new();
        let mut b = VectorClock::new();

        // a = {0: 1, 1: 0}
        // b = {0: 0, 1: 1}
        a.incr(0);
        b.incr(1);
        assert!(!a.happens_before(&b));
        assert!(!b.happens_before(&a));

        // a = {0: 1, 1: 0}
        // b = {0: 1, 1: 1}
        b.join(&a);
        assert!(a.happens_before(&b));

        // a = {0: 1, 1: 0}
        // c = {0: 1, 1: 1, 2: 1}
        let mut c = VectorClock::new();
        c.join(&b);
        c.incr(2);
        assert!(a.happens_before(&c));

        // a = {0: 1, 1: 1, 2: 1}
        // b = {0: 1, 1: 1, 2: 0}
        a.join(&c);
        assert!(b.happens_before(&a));
    }
}
