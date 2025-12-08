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
        thread.vclock.incr(id);
        thread
    }

    pub fn epoch(&self) -> Epoch {
        return self.vclock.get_epoch(self.id);
    }
}
