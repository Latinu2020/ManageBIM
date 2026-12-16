//! OpenCascade in a separate process.
//!
//! OpenCascade is C++ code that reads files made by others. A damaged STEP, or a solid in a DWG that OpenCascade
//! cannot digest, can end in a crash that Rust cannot catch (`catch_unwind` does not see a C++ access violation) and
//! the whole of ManageBIM, with the project you are working on, would close. So the two entry points of
//! `crate::occt` - reading a STEP / IGES / BREP / FCStd file and meshing an ACIS solid of a DWG - run in a child process,
//! `ManageBIM.exe --occt-worker`, and talk to it through its standard input and output:
//!
//! - a frame is `MBOCCT\x01\x7f`, a tag (1 byte), a length (4 bytes) and the payload; the reader looks for the mark, so
//!   anything else the C++ code prints to the output does no harm;
//! - the model comes back in a lossless binary form (`encode_raw`: the triangles stay `f64`, every property stays);
//! - the worker that crashes (or does not answer within the time limit) is killed; the file or the solid that caused it
//!   is reported as an error, everything else goes on. The solids of a DWG are meshed by a small pool of workers, so
//!   one bad solid costs one solid.
//!
//! Without a ManageBIM.exe to start (tests, the command-line tools) or with `MANAGEBIM_OCCT_INPROCESS=1`, the reader
//! runs in the process as before.

use crate::model::{Prop, RawElement, RawModel};
use crate::occt::{BrepMesh, CadKind, MeshQuality};
use glam::DVec3;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

const MARK: [u8; 8] = *b"MBOCCT\x01\x7f";
const MAX_FRAME: usize = 3 << 30;

/// The workers are put in a Windows job that kills them when ManageBIM closes the handle - including a crash, where
/// no Rust code (Drop) runs. Without this, a worker busy with a damaged file outlives the application.
#[cfg(windows)]
mod job {
    use std::sync::OnceLock;

    #[repr(C)]
    struct BasicLimitInformation {
        per_process_user_time_limit: i64,
        per_job_user_time_limit: i64,
        limit_flags: u32,
        minimum_working_set_size: usize,
        maximum_working_set_size: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    struct IoCounters {
        read_operation_count: u64,
        write_operation_count: u64,
        other_operation_count: u64,
        read_transfer_count: u64,
        write_transfer_count: u64,
        other_transfer_count: u64,
    }

    #[repr(C)]
    struct ExtendedLimitInformation {
        basic: BasicLimitInformation,
        io: IoCounters,
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory_used: usize,
        peak_job_memory_used: usize,
    }

    extern "system" {
        fn CreateJobObjectW(attributes: *mut core::ffi::c_void, name: *const u16) -> *mut core::ffi::c_void;
        fn SetInformationJobObject(job: *mut core::ffi::c_void, class: i32, info: *const core::ffi::c_void, len: u32) -> i32;
        fn AssignProcessToJobObject(job: *mut core::ffi::c_void, process: *mut core::ffi::c_void) -> i32;
    }

    const KILL_ON_JOB_CLOSE: u32 = 0x2000;
    const EXTENDED_LIMIT_INFORMATION: i32 = 9;

    /// Created once and kept for the life of the process; the handle closing (normal exit or crash) ends the workers.
    fn handle() -> Option<usize> {
        static JOB: OnceLock<Option<usize>> = OnceLock::new();
        *JOB.get_or_init(|| unsafe {
            let job = CreateJobObjectW(std::ptr::null_mut(), std::ptr::null());
            if job.is_null() {
                return None;
            }
            let mut info: ExtendedLimitInformation = std::mem::zeroed();
            info.basic.limit_flags = KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(job, EXTENDED_LIMIT_INFORMATION, &info as *const _ as *const _, std::mem::size_of::<ExtendedLimitInformation>() as u32) == 0 {
                return None;
            }
            Some(job as usize)
        })
    }

    pub fn assign(child: &std::process::Child) {
        use std::os::windows::io::AsRawHandle;
        if let Some(job) = handle() {
            unsafe { AssignProcessToJobObject(job as *mut core::ffi::c_void, child.as_raw_handle()); }
        }
    }
}

const REQ_LOAD: u8 = 1;
const REQ_BREP: u8 = 2;
const RES_PROGRESS: u8 = 10;
const RES_RAW: u8 = 11;
const RES_BREP: u8 = 12;
const RES_ERR: u8 = 13;

/// the most worker processes meshing the solids of a drawing at the same time
const MAX_POOL: usize = 6;

// ---------------------------------------------------------------- the binary form

struct Wr(Vec<u8>);

impl Wr {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f64(&mut self, v: f64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn i32(&mut self, v: i32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.0.extend_from_slice(s.as_bytes());
    }
    fn v3(&mut self, p: DVec3) {
        self.f64(p.x);
        self.f64(p.y);
        self.f64(p.z);
    }
}

struct Rd<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.p.checked_add(n).filter(|e| *e <= self.b.len()).ok_or("the data of the OpenCascade worker is cut short")?;
        let s = &self.b[self.p..end];
        self.p = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn str(&mut self) -> Result<String, String> {
        let n = self.u32()? as usize;
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
    fn v3(&mut self) -> Result<DVec3, String> {
        Ok(DVec3::new(self.f64()?, self.f64()?, self.f64()?))
    }
    /// a count that cannot be larger than what is left to read (a damaged length must not allocate gigabytes)
    fn count(&mut self, min_item: usize) -> Result<usize, String> {
        let n = self.u32()? as usize;
        if n.saturating_mul(min_item.max(1)) > self.b.len() - self.p {
            return Err("the data of the OpenCascade worker is damaged".into());
        }
        Ok(n)
    }
}

/// A model in a lossless form: names, GUIDs, levels, every property, the triangles as `f64`, the colours.
pub fn encode_raw(m: &RawModel) -> Vec<u8> {
    let mut w = Wr(Vec::with_capacity(1 << 16));
    w.u32(m.info.len() as u32);
    for (k, v) in &m.info {
        w.str(k);
        w.str(v);
    }
    w.u32(m.warnings.len() as u32);
    for s in &m.warnings {
        w.str(s);
    }
    w.u32(m.elements.len() as u32);
    for e in &m.elements {
        for s in [&e.name, &e.ifc_type, &e.guid, &e.storey] {
            w.str(s);
        }
        w.u8(e.default_hidden as u8);
        w.u32(e.props.len() as u32);
        for p in &e.props {
            w.str(&p.group);
            w.str(&p.name);
            w.str(&p.value);
        }
        w.u32(e.tris.len() as u32);
        for t in &e.tris {
            for p in t {
                w.v3(*p);
            }
        }
        w.u32(e.colors.len() as u32);
        for c in &e.colors {
            w.0.extend_from_slice(c);
        }
    }
    w.0
}

pub fn decode_raw(b: &[u8]) -> Result<RawModel, String> {
    let mut r = Rd { b, p: 0 };
    let mut m = RawModel { lines: None, elements: Vec::new(), info: Vec::new(), warnings: Vec::new() };
    for _ in 0..r.count(8)? {
        let (k, v) = (r.str()?, r.str()?);
        m.info.push((k, v));
    }
    for _ in 0..r.count(4)? {
        m.warnings.push(r.str()?);
    }
    for _ in 0..r.count(20)? {
        let (name, ifc_type, guid, storey) = (r.str()?, r.str()?, r.str()?, r.str()?);
        let default_hidden = r.u8()? != 0;
        let mut props = Vec::new();
        for _ in 0..r.count(12)? {
            let (group, name, value) = (r.str()?, r.str()?, r.str()?);
            props.push(Prop { group: group.into(), name: name.into(), value: value.into() });
        }
        let mut tris = Vec::new();
        for _ in 0..r.count(72)? {
            tris.push([r.v3()?, r.v3()?, r.v3()?]);
        }
        let mut colors = Vec::new();
        for _ in 0..r.count(4)? {
            colors.push(r.take(4)?.try_into().unwrap());
        }
        m.elements.push(RawElement { name, ifc_type, guid, storey, props, tris, colors, default_hidden });
    }
    Ok(m)
}

fn encode_brep_req(ints: &[i32], reals: &[f64], q: MeshQuality) -> Vec<u8> {
    let mut w = Wr(Vec::with_capacity(ints.len() * 4 + reals.len() * 8 + 32));
    w.f64(q.rel_deflection);
    w.f64(q.ang_deflection);
    w.u32(ints.len() as u32);
    ints.iter().for_each(|v| w.i32(*v));
    w.u32(reals.len() as u32);
    reals.iter().for_each(|v| w.f64(*v));
    w.0
}

fn decode_brep_req(b: &[u8]) -> Result<(Vec<i32>, Vec<f64>, MeshQuality), String> {
    let mut r = Rd { b, p: 0 };
    let q = MeshQuality { rel_deflection: r.f64()?, ang_deflection: r.f64()? };
    let mut ints = Vec::new();
    for _ in 0..r.count(4)? {
        ints.push(r.i32()?);
    }
    let mut reals = Vec::new();
    for _ in 0..r.count(8)? {
        reals.push(r.f64()?);
    }
    Ok((ints, reals, q))
}

fn encode_brep_res(m: &BrepMesh) -> Vec<u8> {
    let mut w = Wr(Vec::with_capacity(m.tris.len() * 72 + 64));
    for n in [m.faces, m.faces_failed, m.solids, m.open_shells, m.curve_fallbacks] {
        w.u32(n as u32);
    }
    w.u32(m.warnings.len() as u32);
    m.warnings.iter().for_each(|s| w.str(s));
    w.u32(m.tris.len() as u32);
    for t in &m.tris {
        t.iter().for_each(|p| w.v3(*p));
    }
    w.0
}

fn decode_brep_res(b: &[u8]) -> Result<BrepMesh, String> {
    let mut r = Rd { b, p: 0 };
    let mut m = BrepMesh { faces: r.u32()? as usize, faces_failed: r.u32()? as usize, solids: r.u32()? as usize, open_shells: r.u32()? as usize, curve_fallbacks: r.u32()? as usize, ..Default::default() };
    for _ in 0..r.count(4)? {
        m.warnings.push(r.str()?);
    }
    for _ in 0..r.count(72)? {
        m.tris.push([r.v3()?, r.v3()?, r.v3()?]);
    }
    Ok(m)
}

// ---------------------------------------------------------------- the frames

fn write_frame(w: &mut impl Write, tag: u8, payload: &[u8]) -> std::io::Result<()> {
    let mut head = Vec::with_capacity(13);
    head.extend_from_slice(&MARK);
    head.push(tag);
    head.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    w.write_all(&head)?;
    w.write_all(payload)?;
    w.flush()
}

/// The next frame: everything before the mark is skipped (the C++ code may print to the output). None at the end of the
/// stream, or when the frame is cut short.
fn read_frame(r: &mut impl Read) -> Option<(u8, Vec<u8>)> {
    let mut win = [0u8; 8];
    let mut have = 0usize;
    let mut byte = [0u8; 1];
    loop {
        if r.read(&mut byte).ok()? == 0 {
            return None;
        }
        if have < 8 {
            win[have] = byte[0];
            have += 1;
        } else {
            win.copy_within(1.., 0);
            win[7] = byte[0];
        }
        if have == 8 && win == MARK {
            break;
        }
    }
    let mut head = [0u8; 5];
    r.read_exact(&mut head).ok()?;
    let len = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize;
    if len > MAX_FRAME {
        return None;
    }
    let mut payload = vec![0u8; len];
    r.read_exact(&mut payload).ok()?;
    Some((head[0], payload))
}

// ---------------------------------------------------------------- the worker (the child process)

/// `ManageBIM.exe --occt-worker`: answers the requests on the standard input until it ends. Returns the exit code.
pub fn run_worker() -> i32 {
    IN_WORKER.store(true, std::sync::atomic::Ordering::Relaxed);
    let stdin = std::io::stdin();
    let mut input = std::io::BufReader::new(stdin.lock());
    let out = std::sync::Arc::new(Mutex::new(std::io::stdout()));
    let fault = std::env::var("MANAGEBIM_OCCT_WORKER_FAULT").unwrap_or_default();
    let mut requests = 0u32;
    while let Some((tag, payload)) = read_frame(&mut input) {
        requests += 1;
        // test hooks: what a damaged file does to the reader (never set in normal use); "crash_nth:N" crashes the
        // worker on its N-th request
        if fault.strip_prefix("crash_nth:").and_then(|n| n.parse::<u32>().ok()) == Some(requests) {
            std::process::abort();
        }
        match fault.as_str() {
            "crash" => std::process::abort(),
            "hang" => loop {
                std::thread::sleep(Duration::from_secs(3600));
            },
            "garbage" => {
                let mut o = out.lock().unwrap_or_else(|e| e.into_inner());
                let _ = o.write_all(b"\nOCCT says hello \x00\xff\x01 MBOCC\n");
            }
            "cut" => {
                let mut o = out.lock().unwrap_or_else(|e| e.into_inner());
                let _ = o.write_all(&MARK);
                let _ = o.write_all(&[RES_RAW, 255, 255, 255, 127, 1, 2, 3]);
                let _ = o.flush();
                return 3;
            }
            _ => {}
        }
        let reply = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match tag {
            REQ_LOAD => {
                let mut r = Rd { b: &payload, p: 0 };
                let (path, kind, q) = match (|| -> Result<_, String> {
                    let path = r.str()?;
                    let kind = r.u8()?;
                    let q = MeshQuality { rel_deflection: r.f64()?, ang_deflection: r.f64()? };
                    Ok((path, kind, q))
                })() {
                    Ok(v) => v,
                    Err(e) => return (RES_ERR, e.into_bytes()),
                };
                let Some(kind) = CadKind::from_index(kind) else { return (RES_ERR, b"unknown CAD format".to_vec()) };
                let o2 = out.clone();
                let progress = move |f: f32, s: &str| {
                    let mut w = Wr(Vec::new());
                    w.f32(f);
                    w.str(s);
                    if let Ok(mut o) = o2.lock() {
                        let _ = write_frame(&mut *o, RES_PROGRESS, &w.0);
                    }
                };
                match crate::occt::load_inprocess(&path, kind, q, &progress) {
                    Ok(m) => (RES_RAW, encode_raw(&m)),
                    Err(e) => (RES_ERR, e.into_bytes()),
                }
            }
            REQ_BREP => match decode_brep_req(&payload) {
                Ok((ints, reals, q)) => match crate::occt::brep_inprocess(&ints, &reals, q) {
                    Ok(m) => (RES_BREP, encode_brep_res(&m)),
                    Err(e) => (RES_ERR, e.into_bytes()),
                },
                Err(e) => (RES_ERR, e.into_bytes()),
            },
            _ => (RES_ERR, b"unknown request".to_vec()),
        }))
        .unwrap_or_else(|_| (RES_ERR, b"internal error in the OpenCascade reader".to_vec()));
        let mut o = out.lock().unwrap_or_else(|e| e.into_inner());
        if write_frame(&mut *o, reply.0, &reply.1).is_err() {
            return 2;
        }
    }
    0
}

/// true in the worker process: the reader runs in it, not in another process
pub static IN_WORKER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

// ---------------------------------------------------------------- the parent: starting and talking to a worker

/// The program that is started as a worker: `MANAGEBIM_WORKER_EXE`, or the running program when it is ManageBIM itself
/// (not a test, not another tool). None = run in the process.
pub fn worker_exe() -> Option<PathBuf> {
    if std::env::var_os("MANAGEBIM_OCCT_INPROCESS").is_some() || IN_WORKER.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    if let Some(p) = std::env::var_os("MANAGEBIM_WORKER_EXE") {
        return Some(PathBuf::from(p));
    }
    let exe = std::env::current_exe().ok()?;
    let stem = exe.file_stem()?.to_string_lossy().to_lowercase();
    (stem == "managebim").then_some(exe)
}

fn limit(default_secs: u64) -> Duration {
    Duration::from_secs(std::env::var("MANAGEBIM_OCCT_TIMEOUT_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(default_secs))
}

/// A running worker. Dropping it ends the process.
struct Worker {
    child: Child,
    stdin: Option<ChildStdin>,
    rx: Receiver<(u8, Vec<u8>)>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stdin = None;
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Worker {
    fn spawn(exe: &PathBuf) -> Result<Worker, String> {
        let mut c = Command::new(exe);
        c.arg("--occt-worker").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = c.spawn().map_err(|e| format!("the OpenCascade worker could not be started: {e}"))?;
        #[cfg(windows)]
        job::assign(&child);
        let stdin = child.stdin.take();
        let mut out = child.stdout.take().ok_or("the OpenCascade worker has no output")?;
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let mut r = std::io::BufReader::new(&mut out);
            while let Some(f) = read_frame(&mut r) {
                if tx.send(f).is_err() {
                    break;
                }
            }
        });
        Ok(Worker { child, stdin, rx })
    }

    fn send(&mut self, tag: u8, payload: &[u8]) -> Result<(), String> {
        let w = self.stdin.as_mut().ok_or("the OpenCascade worker is closed")?;
        write_frame(w, tag, payload).map_err(|e| format!("the OpenCascade worker does not answer ({e})"))
    }

    /// what to say when the worker is gone
    fn died(&mut self, what: &str) -> String {
        let code = self.child.try_wait().ok().flatten().and_then(|s| s.code());
        std::thread::sleep(Duration::from_millis(20));
        let code = code.or_else(|| self.child.try_wait().ok().flatten().and_then(|s| s.code()));
        format!("OpenCascade stopped while reading {what} (the reader process ended{}). The rest of ManageBIM is not affected.", code.map(|c| format!(" with code {c}")).unwrap_or_default())
    }
}

/// Reads a STEP / IGES / BREP file in a worker process.
pub fn load(path: &str, kind: CadKind, q: MeshQuality, progress: &dyn Fn(f32, &str)) -> Result<RawModel, String> {
    Session::default().load(path, kind, q, progress)
}

/// Reads several files one after another with the same worker (a FreeCAD document has one BREP file per object, and
/// starting a process with the OpenCascade libraries for each one took minutes). The worker is replaced after a crash
/// or a timeout, and ends with the session.
#[derive(Default)]
pub struct Session {
    worker: Option<Worker>,
}

impl Session {
    pub fn load(&mut self, path: &str, kind: CadKind, q: MeshQuality, progress: &dyn Fn(f32, &str)) -> Result<RawModel, String> {
        let Some(exe) = worker_exe() else { return crate::occt::load_inprocess(path, kind, q, progress) };
        let mut w = match self.worker.take() {
            Some(w) => w,
            None => match Worker::spawn(&exe) {
                Ok(w) => w,
                // the worker cannot be started (a blocked program): the reader runs in the process, as before
                Err(_) => return crate::occt::load_inprocess(path, kind, q, progress),
            },
        };
        let mut req = Wr(Vec::new());
        req.str(path);
        req.u8(kind as u8);
        req.f64(q.rel_deflection);
        req.f64(q.ang_deflection);
        w.send(REQ_LOAD, &req.0)?;
        let what = format!("{} ({})", crate::file_name(path), kind.label());
        let reply = loop {
            // the worker reports its progress; no frame at all for this long means it is stuck
            match w.rx.recv_timeout(limit(900)) {
                Ok((RES_PROGRESS, p)) => {
                    let mut r = Rd { b: &p, p: 0 };
                    if let (Ok(f), Ok(s)) = (r.f32(), r.str()) {
                        // when this cancels the load it unwinds: the worker is killed as it is dropped
                        progress(f, &s);
                    }
                }
                Ok((RES_RAW, p)) => break decode_raw(&p),
                Ok((RES_ERR, p)) => break Err(String::from_utf8_lossy(&p).into_owned()),
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => return Err(format!("OpenCascade did not answer while reading {what} for {} s and was stopped. The rest of ManageBIM is not affected.", limit(900).as_secs())),
                Err(RecvTimeoutError::Disconnected) => return Err(w.died(&what)),
            }
        };
        // it answered, so it is fit for the next file
        self.worker = Some(w);
        reply
    }
}

struct Pool {
    idle: Vec<Worker>,
    total: usize,
}

static POOL: Mutex<Pool> = Mutex::new(Pool { idle: Vec::new(), total: 0 });
static FREE: Condvar = Condvar::new();

/// A solid that takes longer than this is given up (a damaged solid can keep OpenCascade busy for minutes; the normal
/// ones take milliseconds). `MANAGEBIM_OCCT_TIMEOUT_SECS` changes it.
const SOLID_SECS: u64 = 10;

/// Meshes a solid described by `ints` / `reals` in a worker of the pool. A crash or a timeout is an error for this
/// solid only: its worker is killed, the next solid gets a new one.
pub fn brep_from_desc(ints: &[i32], reals: &[f64], q: MeshQuality) -> Result<BrepMesh, String> {
    let Some(exe) = worker_exe() else { return crate::occt::brep_inprocess(ints, reals, q) };
    let mut w = {
        let mut p = POOL.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(w) = p.idle.pop() {
                break w;
            }
            if p.total < MAX_POOL {
                p.total += 1;
                drop(p);
                match Worker::spawn(&exe) {
                    Ok(w) => break w,
                    Err(_) => {
                        POOL.lock().unwrap_or_else(|e| e.into_inner()).total -= 1;
                        FREE.notify_one();
                        return crate::occt::brep_inprocess(ints, reals, q);
                    }
                }
            }
            p = FREE.wait(p).unwrap_or_else(|e| e.into_inner());
        }
    };
    // (the mesh, or the error and whether the worker is still usable)
    let res: Result<BrepMesh, (String, bool)> = (|| {
        w.send(REQ_BREP, &encode_brep_req(ints, reals, q)).map_err(|e| (e, false))?;
        loop {
            match w.rx.recv_timeout(limit(SOLID_SECS)) {
                Ok((RES_BREP, p)) => return decode_brep_res(&p).map_err(|e| (e, false)),
                Ok((RES_ERR, p)) => return Err((String::from_utf8_lossy(&p).into_owned(), true)),
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => return Err((format!("OpenCascade did not answer on a solid for {} s and was stopped", limit(SOLID_SECS).as_secs()), false)),
                Err(RecvTimeoutError::Disconnected) => return Err((w.died("a 3D solid of the drawing"), false)),
            }
        }
    })();
    let mut p = POOL.lock().unwrap_or_else(|e| e.into_inner());
    match res {
        Ok(m) => {
            p.idle.push(w);
            FREE.notify_one();
            Ok(m)
        }
        Err((e, alive)) => {
            if alive {
                p.idle.push(w);
            } else {
                // a worker that crashed or hung is not used again
                p.total -= 1;
                drop(p);
                drop(w);
                FREE.notify_one();
            }
            Err(e)
        }
    }
}

/// Ends the idle workers of the pool (when a drawing is done).
pub fn close_pool() {
    let mut p = POOL.lock().unwrap_or_else(|e| e.into_inner());
    let n = p.idle.len();
    p.idle.clear();
    p.total = p.total.saturating_sub(n);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> RawModel {
        let e = |n: &str| RawElement {
            name: n.into(),
            ifc_type: "Part".into(),
            guid: format!("STEP:{n}"),
            storey: "Assembly ăâîșț".into(),
            props: vec![Prop { group: "CAD".into(), name: "Assembly path".into(), value: format!("A/{n}").into() }, Prop { group: "CAD".into(), name: "Faces".into(), value: "12".into() }],
            tris: vec![[DVec3::new(0.1234567890123, -2.5, 1e-9), DVec3::new(1e6 + 0.001, 0.0, 3.0), DVec3::new(-0.0, f64::MIN_POSITIVE, 7.0)]],
            colors: vec![[1, 2, 3, 255]],
            default_hidden: n == "hidden",
        };
        RawModel { lines: None, elements: vec![e("a"), e("hidden")], info: vec![("Converted from".into(), "STEP".into())], warnings: vec!["one warning".into()] }
    }

    #[test]
    fn a_model_survives_the_trip_exactly() {
        let m = model();
        let b = decode_raw(&encode_raw(&m)).unwrap();
        assert_eq!(b.info, m.info);
        assert_eq!(b.warnings, m.warnings);
        assert_eq!(b.elements.len(), 2);
        for (x, y) in b.elements.iter().zip(&m.elements) {
            assert_eq!((&x.name, &x.ifc_type, &x.guid, &x.storey, x.default_hidden), (&y.name, &y.ifc_type, &y.guid, &y.storey, y.default_hidden));
            assert_eq!(x.props.iter().map(|p| (&p.group, &p.name, &p.value)).collect::<Vec<_>>(), y.props.iter().map(|p| (&p.group, &p.name, &p.value)).collect::<Vec<_>>());
            // the triangles are the same bits, not rounded
            assert_eq!(x.tris, y.tris);
            assert_eq!(x.colors, y.colors);
        }
    }

    #[test]
    fn a_cut_or_damaged_model_is_an_error_not_a_crash() {
        let b = encode_raw(&model());
        for cut in [0, 1, 7, b.len() / 2, b.len() - 1] {
            assert!(decode_raw(&b[..cut]).is_err(), "cut at {cut}");
        }
        // a length that claims gigabytes does not allocate them
        let mut bad = vec![0u8; 12];
        bad[0..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode_raw(&bad).is_err());
        // noise
        for seed in 0..50u32 {
            let noise: Vec<u8> = (0..300).map(|i| (i as u32).wrapping_mul(2654435761).wrapping_add(seed * 97) as u8).collect();
            let _ = decode_raw(&noise);
        }
    }

    #[test]
    fn the_solid_request_and_answer_survive_the_trip() {
        let q = MeshQuality { rel_deflection: 0.003, ang_deflection: 0.4 };
        let (i, r, q2) = decode_brep_req(&encode_brep_req(&[1, -2, 3], &[0.5, 1e10, -3.25], q)).unwrap();
        assert_eq!((i, r), (vec![1, -2, 3], vec![0.5, 1e10, -3.25]));
        assert_eq!((q2.rel_deflection, q2.ang_deflection), (0.003, 0.4));
        let m = BrepMesh { tris: vec![[DVec3::X, DVec3::Y, DVec3::Z]], faces: 6, faces_failed: 1, solids: 1, open_shells: 2, curve_fallbacks: 3, warnings: vec!["w".into()] };
        let b = decode_brep_res(&encode_brep_res(&m)).unwrap();
        assert_eq!((b.tris, b.faces, b.faces_failed, b.solids, b.open_shells, b.curve_fallbacks, b.warnings), (m.tris, 6, 1, 1, 2, 3, vec!["w".to_string()]));
        assert!(decode_brep_req(&[1, 2, 3]).is_err() && decode_brep_res(&[]).is_err());
    }

    #[test]
    fn frames_are_found_among_other_output() {
        let mut stream = Vec::new();
        stream.extend_from_slice(b"hello from C++ \n MBOCC MBOCCT\x01 junk");
        write_frame(&mut stream, RES_PROGRESS, b"abc").unwrap();
        stream.extend_from_slice(b"\x00\x00more noise");
        write_frame(&mut stream, RES_RAW, &[9; 1000]).unwrap();
        let mut r = &stream[..];
        assert_eq!(read_frame(&mut r), Some((RES_PROGRESS, b"abc".to_vec())));
        let (t, p) = read_frame(&mut r).unwrap();
        assert_eq!((t, p.len()), (RES_RAW, 1000));
        assert_eq!(read_frame(&mut r), None);
        // a frame cut short, and a length that is too large
        let mut cut = Vec::new();
        write_frame(&mut cut, RES_RAW, &[1; 100]).unwrap();
        assert_eq!(read_frame(&mut &cut[..50]), None);
        let mut huge = MARK.to_vec();
        huge.extend_from_slice(&[RES_RAW, 255, 255, 255, 255]);
        assert_eq!(read_frame(&mut &huge[..]), None);
    }
}

#[cfg(all(test, windows))]
mod parent_death_tests {
    use std::process::{Command, Stdio};

    /// A worker must not outlive ManageBIM, even after a crash where no Drop runs: the Windows job ends it.
    #[test]
    fn a_worker_dies_with_its_parent() {
        if std::env::var_os("MB_JOB_PARENT").is_some() {
            // the parent: a long-running child in the workers' job, its id on stdout, then an exit with no clean-up
            let child = Command::new("ping").args(["-n", "60", "127.0.0.1"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
            super::job::assign(&child);
            println!("CHILD {}", child.id());
            std::process::exit(3);
        }
        let mut parent = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "occt_worker::parent_death_tests::a_worker_dies_with_its_parent", "--nocapture"])
            .env("MB_JOB_PARENT", "1")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        // read only up to the id: the child inherits the pipe, so its end would mean the child's end too
        use std::io::BufRead;
        let lines = std::io::BufReader::new(parent.stdout.take().unwrap()).lines();
        let pid: u32 = lines.map_while(Result::ok).find_map(|l| l.trim().strip_prefix("CHILD ")?.parse().ok()).expect("the parent printed no child id");
        parent.wait().unwrap();
        let alive = || {
            let l = Command::new("tasklist").args(["/FI", &format!("PID eq {pid}"), "/NH"]).output().unwrap();
            String::from_utf8_lossy(&l.stdout).to_ascii_lowercase().contains("ping")
        };
        for _ in 0..50 {
            if !alive() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        panic!("the child {pid} outlived its parent");
    }
}
