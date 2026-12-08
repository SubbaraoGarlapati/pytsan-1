// Copyright (c) Meta Platforms, Inc. and affiliates.

use pyo3::prelude::*;
use std::ffi::c_void;
use std::pin::Pin;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::vector_clock::{Epoch, ThreadID, VectorClock};

static NEXT_THREAD_ID: AtomicU32 = AtomicU32::new(0);

fn get_next_thread_id() -> ThreadID {
    NEXT_THREAD_ID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug)]
pub struct Thread {
    pub id: ThreadID,
    pub vclock: VectorClock,
}

impl Thread {
    pub fn new(id: ThreadID) -> Self {
        let mut thread = Self {
            id,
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
        self.vclock.get_epoch(self.id)
    }

    pub fn incr_epoch(&mut self) {
        self.vclock.incr(self.id)
    }
}

// Manages the lifetime of per-thread state
#[pyclass]
struct ThreadHolder {
    // Pragma needed to suppress a warning that `thread` is never read (because
    // we only use this struct to manage the lifetime of the thread).
    #[allow(dead_code)]
    thread: Pin<Box<Thread>>,
}

// Construct a new Thread whose lifetime is the same as the current
// PyThreadState
//
// Returns null on error with a Python exception set.
fn new_thread() -> *mut Thread {
    let id = get_next_thread_id();
    let mut thread = Box::pin(Thread::new(id));
    let thread_ptr: *mut Thread = &mut *thread;
    let result = Python::attach(|py| -> PyResult<()> {
        let holder = Bound::new(py, ThreadHolder { thread })?;
        let pytsan = py.import("pytsan")?;
        let threads = pytsan.getattr("_THREADS")?;
        let name = format!("thread_{}", id);
        threads.setattr(name, holder)?;
        Ok(())
    });
    match result {
        Ok(()) => thread_ptr,
        Err(pyerr) => {
            let _ = Python::attach(|py| -> PyResult<()> {
                pyerr.restore(py);
                Ok(())
            });
            std::ptr::null_mut()
        }
    }
}

unsafe extern "C" {
    fn PyTSAN_GetThread() -> *mut c_void;
    fn PyTSAN_SetThread(thread: *mut c_void);
}

// Get the Thread for the current PyThreadState, creating it if one doesn't
// exist
pub fn get_or_create_thread() -> *mut Thread {
    unsafe {
        let mut thread = PyTSAN_GetThread() as *mut Thread;
        if thread.is_null() {
            thread = new_thread();
            PyTSAN_SetThread(thread as *mut c_void);
        }
        thread
    }
}
