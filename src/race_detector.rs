// Copyright (c) Meta Platforms, Inc. and affiliates.

use pyo3::ffi;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyModule, PyString};
use std::cell::Cell;
use std::cmp;
use std::collections::{HashMap, HashSet};
use std::ffi::{CStr, c_int};
use std::fs::OpenOptions;
use std::hash::Hash;
use std::io;
use std::process;
use std::sync::{LazyLock, Mutex, OnceLock};

use crate::reftracer::{RefTracerEvent, register_reftracer_callback};
use crate::stack::{CallStackEntry, print_stack};
use crate::suppressions::is_stack_suppressed;
use crate::thread::{Thread, get_or_create_thread};
use crate::vector_clock::{Epoch, ThreadID, VectorClock};

static DETECTOR: LazyLock<RaceDetector> = LazyLock::new(|| {
    let detector = RaceDetector::new();
    register_reftracer_callback(on_reftracer_event);
    detector
});

// Tracks unique races that have been reported to avoid duplicate reports.
static REPORTED_RACES: LazyLock<Mutex<HashSet<Race>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

static RACE_LOG: OnceLock<Mutex<Box<dyn io::Write + Send>>> = OnceLock::new();

// Initialize the race log output.
//
// Races are written to stderr if `log_path` is None.
//
// If `log_path` is "stdout" or "stderr", the log is written to the corresponding
// standard stream. Otherwise, the file is created if it doesn't exist and opened
// in append mode if it does. Any `%pid` qualifiers in the file path are replaced
// with the current process ID.
fn expand_log_path(path: &str) -> String {
    path.replace("%pid", &process::id().to_string())
}

pub fn init_race_log(log_path: &Option<String>) -> io::Result<()> {
    let writer: Box<dyn io::Write + Send> = match log_path {
        Some(path) if path == "stdout" => Box::new(io::stdout()),
        Some(path) if path == "stderr" => Box::new(io::stderr()),
        Some(path) => {
            let path = expand_log_path(path);
            let file = OpenOptions::new().create(true).append(true).open(path)?;
            Box::new(file)
        }
        None => Box::new(io::stderr()),
    };
    let _ = RACE_LOG.set(Mutex::new(writer));
    Ok(())
}

type Addr = usize;
type AttributeName = Vec<u32>;

thread_local! {
    static IN_HOOK: Cell<bool> = const { Cell::new(false) };
}

struct HookGuard;

impl HookGuard {
    fn enter() -> Option<Self> {
        // Skip during interpreter shutdown to avoid crashes.
        if unsafe { ffi::Py_IsFinalizing() } != 0 || IN_HOOK.with(|active| active.replace(true)) {
            None
        } else {
            Some(Self)
        }
    }
}

impl Drop for HookGuard {
    fn drop(&mut self) {
        IN_HOOK.with(|active| active.set(false));
    }
}

fn on_reftracer_event(addr: Addr, event: RefTracerEvent) {
    if event == RefTracerEvent::Destroy {
        DETECTOR.remove_object(addr);
    }
}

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

type PyStack = Vec<CallStackEntry>;

#[derive(Clone, Debug)]
pub struct AccessInfo {
    thread_id: ThreadID,
    epoch: Epoch,
    stack: PyStack,
}

impl AccessInfo {
    fn new(thread: &Thread, stack: PyStack) -> Self {
        Self {
            thread_id: thread.id,
            epoch: thread.epoch(),
            stack,
        }
    }
}

// Metadata about a read or write of a variable
#[derive(Clone, Debug)]
pub enum Access {
    Read(AccessInfo),
    Write(AccessInfo),
}

impl Access {
    fn kind(&self) -> AccessKind {
        match self {
            Access::Read(_) => AccessKind::Read,
            Access::Write(_) => AccessKind::Write,
        }
    }

    fn stack(&self) -> &PyStack {
        match self {
            Access::Read(info) => &info.stack,
            Access::Write(info) => &info.stack,
        }
    }
}

const MAX_VAR_READS: usize = 4;

// State for variables that are being tracked
struct Var {
    last_write: Option<AccessInfo>,
    // A circular buffer of the last MAX_VAR_READS reads
    reads: [Option<AccessInfo>; MAX_VAR_READS],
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
            reads: [const { None }; MAX_VAR_READS],
            num_reads: 0,
            evict_idx: 0,
        }
    }

    fn add_read(&mut self, info: AccessInfo) {
        self.reads[self.evict_idx] = Some(info);
        self.num_reads = cmp::min(self.num_reads + 1, MAX_VAR_READS);
        self.evict_idx = (self.evict_idx + 1) % MAX_VAR_READS;
    }

    // Get the read at offset idx, where an idx of 0 get the most recent read
    // and MAX_VAR_READS - 1 returns the oldest read.
    fn get_read(&self, idx: usize) -> Option<&AccessInfo> {
        if idx >= self.num_reads {
            return None;
        }
        let idx = self.evict_idx.wrapping_sub(idx).wrapping_sub(1) % MAX_VAR_READS;
        self.reads[idx].as_ref()
    }

    fn iter_reads<'a>(&'a self) -> VarReadIterator<'a> {
        VarReadIterator::new(self)
    }

    fn read(&mut self, thread: &Thread, stack: PyStack) -> Option<Access> {
        self.add_read(AccessInfo::new(thread, stack));
        // Check for a write-read race
        self.last_write
            .as_ref()
            .filter(|write| write.epoch > thread.vclock.get_epoch(write.thread_id))
            .map(|write| Access::Write(write.clone()))
    }

    fn write(&mut self, thread: &Thread, stack: PyStack) -> Option<Access> {
        let previous = self.last_write.replace(AccessInfo::new(thread, stack));
        // Check for a write-write race
        if let Some(write) = previous {
            if write.epoch > thread.vclock.get_epoch(write.thread_id) {
                return Some(Access::Write(write));
            }
        }
        // Check for a read-write race
        self.iter_reads()
            .find(|read| read.epoch > thread.vclock.get_epoch(read.thread_id))
            .map(|read| Access::Read(read.clone()))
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
        VarReadIterator { var, idx: 0 }
    }
}

impl<'a> Iterator for VarReadIterator<'a> {
    type Item = &'a AccessInfo;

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
    attributes: Mutex<HashMap<Addr, HashMap<AttributeName, Var>>>,
}

impl RaceDetector {
    pub fn new() -> Self {
        Self {
            locks: Mutex::new(HashMap::new()),
            vars: Mutex::new(HashMap::new()),
            attributes: Mutex::new(HashMap::new()),
        }
    }

    fn map_var<F, T>(&self, vaddr: Addr, f: F) -> T
    where
        F: FnOnce(&mut Var) -> T,
    {
        let mut var_map = self.vars.lock().unwrap();
        let var = var_map.entry(vaddr).or_insert_with(Var::new);
        f(var)
    }

    // Handle a read of vaddr by thread.
    //
    // Returns Some(Access) when a race is detected (though the returned access
    // will always be a write).
    pub fn handle_read(&self, thread: &Thread, vaddr: Addr, stack: PyStack) -> Option<Access> {
        self.map_var(vaddr, |var| var.read(thread, stack))
    }

    // Handle a write to vaddr by thread
    //
    // Returns Some(Access) when a race is detected.
    pub fn handle_write(&self, thread: &Thread, vaddr: Addr, stack: PyStack) -> Option<Access> {
        self.map_var(vaddr, |var| var.write(thread, stack))
    }

    fn handle_attribute(
        &self,
        thread: &Thread,
        owner: Addr,
        name: &[u32],
        stack: PyStack,
        kind: AccessKind,
    ) -> Option<Access> {
        let mut attributes = self.attributes.lock().unwrap();
        let fields = attributes.entry(owner).or_default();
        if !fields.contains_key(name) {
            fields.insert(name.to_owned(), Var::new());
        }
        let var = fields.get_mut(name).unwrap();
        match kind {
            AccessKind::Read => var.read(thread, stack),
            AccessKind::Write => var.write(thread, stack),
        }
    }

    fn map_lock<F, T>(&self, laddr: Addr, mut f: F) -> T
    where
        F: FnMut(&mut Lock) -> T,
    {
        let mut lock_map = self.locks.lock().unwrap();
        let lock = lock_map.entry(laddr).or_insert_with(Lock::new);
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

    // Remove tracking (if any) from addr, called when Python objects are
    // destroyed.
    pub fn remove_object(&self, addr: Addr) {
        // An object can have entries in more than one map.
        // We can remove these entries separately. No thread can access the object now.
        {
            let mut var_map = self.vars.lock().unwrap();
            var_map.remove(&addr);
        }
        {
            let mut lock_map = self.locks.lock().unwrap();
            lock_map.remove(&addr);
        }
        self.attributes.lock().unwrap().remove(&addr);
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum AccessKind {
    Read,
    Write,
}

impl AccessKind {
    pub fn to_str(&self) -> &'static str {
        match self {
            AccessKind::Read => "read",
            AccessKind::Write => "write",
        }
    }
}

enum PyTsanFrame {}

unsafe extern "C" {
    fn PyTSAN_GetFirstFrame() -> *mut PyTsanFrame;
    fn PyTSAN_GetNextFrame(frame: *mut PyTsanFrame) -> *mut PyTsanFrame;
    fn PyTSAN_GetFrameInfo(
        frame: *mut PyTsanFrame,
        filename_out: *mut *mut ffi::PyObject,
        codename_out: *mut *mut ffi::PyObject,
        lineno_out: *mut c_int,
    ) -> c_int;
}

unsafe fn pyobject_to_string(obj: *mut ffi::PyObject) -> String {
    if obj.is_null() {
        return "<unknown>".to_string();
    }
    let ptr = unsafe { ffi::PyUnicode_AsUTF8(obj) };
    if ptr.is_null() {
        unsafe { ffi::PyErr_Clear() };
        return "<unknown>".to_string();
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}

fn get_py_stack() -> PyStack {
    Python::attach(|_py| {
        let mut stack: PyStack = Vec::new();
        let mut frame = unsafe { PyTSAN_GetFirstFrame() };

        while !frame.is_null() {
            let mut filename_obj: *mut ffi::PyObject = std::ptr::null_mut();
            let mut codename_obj: *mut ffi::PyObject = std::ptr::null_mut();
            let mut lineno: c_int = 0;

            let got_info = unsafe {
                PyTSAN_GetFrameInfo(frame, &mut filename_obj, &mut codename_obj, &mut lineno)
            };

            if got_info != 0 {
                let filename = unsafe { pyobject_to_string(filename_obj) };
                let codename = unsafe { pyobject_to_string(codename_obj) };

                stack.push(CallStackEntry {
                    filename,
                    codename,
                    lineno,
                });
            }
            frame = unsafe { PyTSAN_GetNextFrame(frame) };
        }
        stack
    })
}

fn map_thread<F>(f: F) -> c_int
where
    F: FnOnce(&mut Thread),
{
    let raw_thread = get_or_create_thread();
    if raw_thread.is_null() {
        return -1;
    }
    let t = unsafe { &mut *raw_thread };
    f(t);
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn PyTSAN_HandleLock(lock: *const ffi::PyObject) -> c_int {
    let Some(_guard) = HookGuard::enter() else {
        return 0;
    };
    map_thread(|thread| DETECTOR.handle_lock(thread, lock as Addr))
}

#[unsafe(no_mangle)]
pub extern "C" fn PyTSAN_HandleUnlock(lock: *const ffi::PyObject) -> c_int {
    let Some(_guard) = HookGuard::enter() else {
        return 0;
    };
    map_thread(|thread| DETECTOR.handle_unlock(thread, lock as Addr))
}

// Get the type name of a Python object from its address.
unsafe fn get_object_type_name(addr: Addr) -> &'static str {
    let obj = addr as *const ffi::PyObject;
    if obj.is_null() {
        return "<null>";
    }
    let ob_type = unsafe { (*obj).ob_type };
    if ob_type.is_null() {
        return "<unknown>";
    }
    let tp_name = unsafe { (*ob_type).tp_name };
    if tp_name.is_null() {
        return "<unknown>";
    }
    unsafe { CStr::from_ptr(tp_name) }
        .to_str()
        .unwrap_or("<unknown>")
}

unsafe fn describe_object(addr: Addr) -> String {
    let type_name = unsafe { get_object_type_name(addr) };
    if type_name != "dict" {
        return type_name.to_owned();
    }
    match unsafe { globals_module_name(addr) } {
        Some(name) => format!("globals of '{name}'"),
        None => type_name.to_owned(),
    }
}

// If `addr` is some module's `__dict__`, return that module's name.
unsafe fn globals_module_name(addr: Addr) -> Option<String> {
    let py = unsafe { Python::assume_attached() };
    let dict = unsafe { Bound::from_borrowed_ptr(py, addr as *mut ffi::PyObject) }
        .cast_into_exact::<PyDict>()
        .ok()?;
    // The lookups below both suppress and set errors, so stash whatever
    // exception the interpreter was already carrying.
    let raised = PyErr::take(py);
    let name = lookup_module_name(py, &dict).ok().flatten();
    if let Some(raised) = raised {
        raised.restore(py);
    }
    name
}

fn lookup_module_name(py: Python<'_>, dict: &Bound<'_, PyDict>) -> PyResult<Option<String>> {
    let Some(name) = dict.get_item("__name__")? else {
        return Ok(None);
    };
    let Ok(name) = name.cast::<PyString>() else {
        return Ok(None);
    };
    let modules = py
        .import("sys")?
        .getattr("modules")?
        .cast_into::<PyDict>()
        .map_err(PyErr::from)?;
    let Some(module) = modules.get_item(name)? else {
        return Ok(None);
    };
    let Ok(module) = module.cast::<PyModule>() else {
        return Ok(None);
    };
    // Any dict can carry a __name__ (e.g. globals().copy()) so rely on identity for proof
    if !module.dict().is(dict) {
        return Ok(None);
    }
    Ok(Some(name.to_str()?.to_owned()))
}

// Key used to identify unique races for deduplication.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct Race {
    cur_stack: PyStack,
    cur_access: AccessKind,
    prev_stack: PyStack,
    prev_access: AccessKind,
    attribute: Option<AttributeName>,
}

impl Race {
    fn new(
        cur_stack: PyStack,
        cur_access: AccessKind,
        prev_stack: PyStack,
        prev_access: AccessKind,
    ) -> Self {
        Self {
            cur_stack,
            cur_access,
            prev_stack,
            prev_access,
            attribute: None,
        }
    }
}

fn report_race(vaddr: Addr, race: Race, log: &mut impl io::Write) -> io::Result<()> {
    {
        let mut reported = REPORTED_RACES.lock().unwrap();
        if reported.contains(&race) {
            // Race was already reported, skip
            return Ok(());
        }
        reported.insert(race.clone());
    }

    // Check if this race should be suppressed
    if is_stack_suppressed(&race.cur_stack) {
        return Ok(());
    }

    writeln!(log, "====================")?;
    writeln!(
        log,
        "WARNING: PyTSAN: {}-{} race on {:#x} ({}):",
        race.prev_access.to_str(),
        race.cur_access.to_str(),
        vaddr,
        unsafe { describe_object(vaddr) }
    )?;
    if let Some(name) = &race.attribute {
        write!(log, "Attribute: \"")?;
        for &codepoint in name {
            match codepoint {
                34 => write!(log, "\\\"")?,
                92 => write!(log, "\\\\")?,
                0..=31 | 0xd800..=0xdfff => write!(log, "\\u{codepoint:04x}")?,
                _ => write!(log, "{}", char::from_u32(codepoint).unwrap())?,
            }
        }
        writeln!(log, "\"")?;
    }
    writeln!(log, "Current {}:", race.cur_access.to_str())?;
    print_stack(&race.cur_stack, log)?;
    writeln!(log, "Previous {}:", race.prev_access.to_str())?;
    print_stack(&race.prev_stack, log)?;
    writeln!(log, "====================")?;
    Ok(())
}

fn report_race_to_log(vaddr: Addr, race: Race) -> io::Result<()> {
    // Formatting the object description may call back into Python and re-enter
    // PyTSAN, so finish rendering before holding the non-reentrant log mutex.
    let mut buffer = Vec::new();
    report_race(vaddr, race, &mut buffer)?;
    let mut log = RACE_LOG
        .get_or_init(|| Mutex::new(Box::new(io::stderr())))
        .lock()
        .unwrap();
    log.write_all(&buffer)
}

#[unsafe(no_mangle)]
pub extern "C" fn PyTSAN_HandleWrite(obj: *const ffi::PyObject) -> c_int {
    let Some(_guard) = HookGuard::enter() else {
        return 0;
    };
    let stack = get_py_stack();

    let vaddr = obj as Addr;
    let mut race = None;
    let result = map_thread(|thread| {
        if let Some(prev_acc) = DETECTOR.handle_write(thread, vaddr, stack.clone()) {
            race = Some(Race::new(
                stack,
                AccessKind::Write,
                prev_acc.stack().clone(),
                prev_acc.kind(),
            ));
        }
    });
    if result < 0 {
        return result;
    }
    if let Some(race) = race
        && let Err(e) = report_race_to_log(vaddr, race)
    {
        eprintln!("failed to report race: {e}");
    }
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn PyTSAN_HandleRead(obj: *const ffi::PyObject) -> c_int {
    let Some(_guard) = HookGuard::enter() else {
        return 0;
    };
    let stack = get_py_stack();

    let vaddr = obj as Addr;
    let mut race = None;
    let result = map_thread(|thread| {
        if let Some(prev_write) = DETECTOR.handle_read(thread, vaddr, stack.clone()) {
            race = Some(Race::new(
                stack,
                AccessKind::Read,
                prev_write.stack().clone(),
                prev_write.kind(),
            ));
        }
    });
    if result < 0 {
        return result;
    }
    if let Some(race) = race
        && let Err(e) = report_race_to_log(vaddr, race)
    {
        eprintln!("failed to report race: {e}");
    }
    0
}

fn handle_attribute(
    obj: *const ffi::PyObject,
    name: *mut ffi::PyObject,
    kind: AccessKind,
) -> c_int {
    let Some(_guard) = HookGuard::enter() else {
        return 0;
    };
    let length = unsafe { ffi::PyUnicode_GetLength(name) };
    if length < 0 {
        return -1;
    }
    // Attribute names can contain null characters and lone surrogates.
    // Store code points to preserve them.
    let name: AttributeName = (0..length)
        .map(|index| unsafe { ffi::PyUnicode_ReadChar(name, index) })
        .collect();
    let stack = get_py_stack();
    map_thread(|thread| {
        if let Some(previous) =
            DETECTOR.handle_attribute(thread, obj as Addr, &name, stack.clone(), kind)
        {
            let mut race = Race::new(stack, kind, previous.stack().clone(), previous.kind());
            race.attribute = Some(name);
            if let Err(error) = report_race_to_log(obj as Addr, race) {
                eprintln!("failed to report race: {error}");
            }
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn PyTSAN_HandleAttrRead(
    obj: *const ffi::PyObject,
    name: *mut ffi::PyObject,
) -> c_int {
    handle_attribute(obj, name, AccessKind::Read)
}

#[unsafe(no_mangle)]
pub extern "C" fn PyTSAN_HandleAttrWrite(
    obj: *const ffi::PyObject,
    name: *mut ffi::PyObject,
) -> c_int {
    handle_attribute(obj, name, AccessKind::Write)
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
    fn test_expand_log_path_replaces_pid_qualifiers() {
        let pid = process::id();
        assert_eq!(
            expand_log_path("/tmp/pytsan-%pid-%pid.log"),
            format!("/tmp/pytsan-{pid}-{pid}.log"),
            "all %pid qualifiers should be replaced"
        );
        assert_eq!(
            expand_log_path("/tmp/pytsan.log"),
            "/tmp/pytsan.log",
            "paths without a %pid qualifier should be unchanged"
        );
    }

    #[test]
    fn test_write_write_race() {
        let t0 = Thread::new(100);
        let t1 = Thread::new(200);
        let rd = RaceDetector::new();
        let vaddr = 0;

        let res = rd.handle_write(&t0, vaddr, Vec::new());
        assert!(res.is_none());

        let res = rd.handle_write(&t1, vaddr, Vec::new());
        let racing_access = res.expect("No racing access!");
        assert!(matches!(racing_access, Access::Write(_)));
    }

    #[test]
    fn test_attribute_identity_and_lifetime() {
        let t0 = Thread::new(100);
        let t1 = Thread::new(200);
        let rd = RaceDetector::new();
        let x = vec![u32::from('x')];
        let y = vec![u32::from('y')];
        assert!(
            rd.handle_attribute(&t0, 1, &x, vec![], AccessKind::Write)
                .is_none()
        );
        assert!(
            rd.handle_attribute(&t1, 2, &x, vec![], AccessKind::Read)
                .is_none()
        );
        assert!(
            rd.handle_attribute(&t1, 1, &y, vec![], AccessKind::Read)
                .is_none()
        );
        assert!(rd.handle_read(&t1, 1, vec![]).is_none());
        assert!(matches!(
            rd.handle_attribute(&t1, 1, &x, vec![], AccessKind::Read),
            Some(Access::Write(_))
        ));
        rd.remove_object(1);
        assert!(
            rd.handle_attribute(&t1, 1, &x, vec![], AccessKind::Read)
                .is_none()
        );
    }

    #[test]
    fn test_attribute_access_kinds_and_locks() {
        for first in [AccessKind::Read, AccessKind::Write] {
            for second in [AccessKind::Read, AccessKind::Write] {
                for locked in [false, true] {
                    let mut t0 = Thread::new(100);
                    let mut t1 = Thread::new(200);
                    let rd = RaceDetector::new();
                    let name = vec![u32::from('x')];
                    if locked {
                        rd.handle_lock(&mut t0, 3);
                    }
                    assert!(rd.handle_attribute(&t0, 1, &name, vec![], first).is_none());
                    if locked {
                        rd.handle_unlock(&mut t0, 3);
                        rd.handle_lock(&mut t1, 3);
                    }
                    let race = rd.handle_attribute(&t1, 1, &name, vec![], second);
                    assert_eq!(
                        race.is_some(),
                        !locked && (first == AccessKind::Write || second == AccessKind::Write)
                    );
                }
            }
        }
    }

    #[test]
    fn test_attribute_report_names() {
        let mut buffer = Vec::new();
        let mut race = Race::new(vec![], AccessKind::Read, vec![], AccessKind::Write);
        for name in [vec![34, 92, 10, 0, 0xd800, 0x1f642], vec![u32::from('x')]] {
            race.attribute = Some(name);
            report_race(0, race.clone(), &mut buffer).unwrap();
        }
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("Attribute: \"\\\"\\\\\\u000a\\u0000\\ud800🙂\""));
        assert!(output.contains("Attribute: \"x\""));
    }

    #[test]
    fn test_write_read_race() {
        let t0 = Thread::new(100);
        let t1 = Thread::new(200);
        let rd = RaceDetector::new();
        let vaddr = 0;

        let res = rd.handle_write(&t0, vaddr, Vec::new());
        assert!(res.is_none());

        let res = rd.handle_read(&t1, vaddr, Vec::new());
        let racing_access = res.expect("No racing access!");
        assert!(matches!(racing_access, Access::Write(_)));
    }

    #[test]
    fn test_read_write_race() {
        let t0 = Thread::new(100);
        let t1 = Thread::new(200);
        let rd = RaceDetector::new();
        let vaddr = 0;

        let res = rd.handle_read(&t0, vaddr, Vec::new());
        assert!(res.is_none());

        let res = rd.handle_write(&t1, vaddr, Vec::new());
        let racing_access = res.expect("No racing access!");
        assert!(matches!(racing_access, Access::Read(_)));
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
            let res = rd.handle_read(&t0, vaddr, Vec::new());
            assert!(res.is_none());
        }];

        with_lock![laddr, rd, t1, {
            let res = rd.handle_read(&t1, vaddr, Vec::new());
            assert!(res.is_none());
        }];

        with_lock![laddr, rd, t2, {
            let res = rd.handle_read(&t2, vaddr, Vec::new());
            assert!(res.is_none());
        }];

        let res = rd.handle_read(&t3, vaddr, Vec::new());
        assert!(res.is_none());

        with_lock![laddr, rd, t4, {
            let res = rd.handle_write(&t4, vaddr, Vec::new());
            let racing_access = res.expect("No racing access!");
            assert!(matches!(racing_access, Access::Read(_)));
        }];

        with_lock![laddr, rd, t0, {
            let res = rd.handle_read(&t0, vaddr, Vec::new());
            assert!(res.is_none());
        }];

        with_lock![laddr, rd, t0, {
            let res = rd.handle_read(&t0, vaddr, Vec::new());
            assert!(res.is_none());
        }];

        with_lock![laddr, rd, t0, {
            let res = rd.handle_read(&t0, vaddr, Vec::new());
            assert!(res.is_none());
        }];

        rd.handle_read(&t2, vaddr, Vec::new());

        with_lock![laddr, rd, t3, {
            let res = rd.handle_write(&t3, vaddr, Vec::new());
            let racing_access = res.expect("No racing access!");
            assert!(matches!(racing_access, Access::Read(_)));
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
            let res = rd.handle_write(&t0, vaddr, Vec::new());
            assert!(res.is_none());
        }];

        with_lock![laddr, rd, t1, {
            let res = rd.handle_write(&t1, vaddr, Vec::new());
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
            let res = rd.handle_write(&t0, vaddr, Vec::new());
            assert!(res.is_none());
        }];

        with_lock![laddr, rd, t1, {
            let res = rd.handle_read(&t1, vaddr, Vec::new());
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
            let res = rd.handle_read(&t0, vaddr, Vec::new());
            assert!(res.is_none());
        }];

        with_lock![laddr, rd, t1, {
            let res = rd.handle_write(&t1, vaddr, Vec::new());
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
        var.add_read(AccessInfo::new(&thread, Vec::new()));
        let reads: Vec<_> = var.iter_reads().collect();
        assert_eq!(reads.len(), 1);
        assert_eq!(reads[0].thread_id, thread.id);
        assert_eq!(reads[0].epoch, thread.epoch());

        // We should overwrite old reads once the buffer is full
        let mut epochs: Vec<Epoch> = Vec::new();
        for _ in 0..MAX_VAR_READS {
            thread.incr_epoch();
            var.add_read(AccessInfo::new(&thread, Vec::new()));
            epochs.push(thread.epoch());
        }
        epochs.reverse();

        // Check that we have exactly MAX_VAR_READS reads
        let reads: Vec<_> = var.iter_reads().collect();
        assert_eq!(reads.len(), MAX_VAR_READS);

        // Check that they have the expected epochs (most recent first)
        for (i, read) in reads.iter().enumerate() {
            assert_eq!(read.epoch, epochs[i]);
        }
    }

    #[test]
    fn test_report_unique_races() {
        let race0 = Race {
            attribute: None,
            cur_stack: vec![
                CallStackEntry {
                    filename: "test.py".to_string(),
                    codename: "foo".to_string(),
                    lineno: 1,
                },
                CallStackEntry {
                    filename: "test.py".to_string(),
                    codename: "bar".to_string(),
                    lineno: 10,
                },
            ],
            cur_access: AccessKind::Read,
            prev_stack: vec![CallStackEntry {
                filename: "test.py".to_string(),
                codename: "writer".to_string(),
                lineno: 20,
            }],
            prev_access: AccessKind::Write,
        };
        let race1 = Race {
            attribute: None,
            cur_stack: vec![
                CallStackEntry {
                    filename: crate::test_fixture("linecache_test.txt"),
                    codename: "foo".to_string(),
                    lineno: 1,
                },
                CallStackEntry {
                    filename: "test.py".to_string(),
                    codename: "baz".to_string(),
                    lineno: 5,
                },
            ],
            cur_access: AccessKind::Read,
            prev_stack: vec![CallStackEntry {
                filename: "test.py".to_string(),
                codename: "writer2".to_string(),
                lineno: 25,
            }],
            prev_access: AccessKind::Write,
        };
        let mut buffer: Vec<u8> = Vec::new();
        let _ = report_race(0, race0.clone(), &mut buffer);
        let _ = report_race(0, race0.clone(), &mut buffer);
        let _ = report_race(0, race1.clone(), &mut buffer);
        let _ = report_race(0, race1.clone(), &mut buffer);
        let expected = "====================
WARNING: PyTSAN: write-read race on 0x0 (<null>):
Current read:
  File 'test.py', line 1, in foo
  File 'test.py', line 10, in bar
Previous write:
  File 'test.py', line 20, in writer
====================
====================
WARNING: PyTSAN: write-read race on 0x0 (<null>):
Current read:
  File 'src/testdata/linecache_test.txt', line 1, in foo
    line one
  File 'test.py', line 5, in baz
Previous write:
  File 'test.py', line 25, in writer2
====================
"
        .to_string();
        let expected = expected.replace(
            "src/testdata/linecache_test.txt",
            &crate::test_fixture("linecache_test.txt"),
        );
        assert_eq!(String::from_utf8(buffer).unwrap(), expected);
    }
}
