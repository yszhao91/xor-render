//! 仅测试且显式开关的冷观测；不持GPU/作者/IR，不参与原程序身份或预算。
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    hash::{Hash, Hasher},
    io::Write,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        OnceLock,
    },
};
use web_time::Instant;
mod capture;
mod hlsl;
pub(in crate::canvas_wgpu::scene) use capture::begin_native;
const MAX_EVENTS: u64 = 2048;
const MAX_BYTES: u64 = 64 * 1024 * 1024;
static TRACE: OnceLock<Option<Trace>> = OnceLock::new();
struct Trace {
    dir: PathBuf,
    clock: Instant,
    next: AtomicU64,
    bytes: AtomicU64,
    captures: AtomicU64,
    failed: AtomicBool,
}
fn trace() -> Option<&'static Trace> {
    TRACE
        .get_or_init(|| {
            let dir = PathBuf::from(std::env::var_os("XOR_XSL_COLD_TRACE_DIR")?);
            if !dir.is_absolute() {
                eprintln!("XOR_COLD_OBSERVATION_ERROR: 需绝对新目录");
                return None;
            }
            if let Err(error) = fs::create_dir(&dir) {
                eprintln!("XOR_COLD_OBSERVATION_ERROR: {error}");
                return None;
            }
            Some(Trace {
                dir,
                clock: Instant::now(),
                next: AtomicU64::new(1),
                bytes: AtomicU64::new(0),
                captures: AtomicU64::new(0),
                failed: AtomicBool::new(false),
            })
        })
        .as_ref()
}
impl Trace {
    fn now(&self) -> u64 {
        self.clock
            .elapsed()
            .as_nanos()
            .try_into()
            .unwrap_or(u64::MAX)
    }
    fn fail(&self, error: impl std::fmt::Display) {
        self.failed.store(true, Ordering::Relaxed);
        eprintln!("XOR_COLD_OBSERVATION_ERROR: {error}");
    }
    fn write(&self, name: &str, bytes: &[u8]) -> bool {
        if self
            .bytes
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |old| {
                old.checked_add(bytes.len() as u64)
                    .filter(|v| *v <= MAX_BYTES)
            })
            .is_err()
        {
            self.fail("诊断输出超64MiB");
            return false;
        }
        let result = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.dir.join(name))
            .and_then(|mut file| file.write_all(bytes));
        if let Err(error) = result {
            self.fail(error);
            false
        } else {
            true
        }
    }
}
pub(in crate::canvas_wgpu::scene) struct Span {
    trace: &'static Trace,
    id: u64,
    group: Option<u64>,
    kind: &'static str,
    begin: u64,
    metadata: Value,
    artifacts: Vec<Value>,
}
pub(in crate::canvas_wgpu::scene) fn begin_api(
    kind: &'static str,
    group: Option<u64>,
    metadata: impl FnOnce() -> Value,
) -> Option<Span> {
    let trace = trace()?;
    let id = trace.next.fetch_add(1, Ordering::Relaxed);
    if id > MAX_EVENTS {
        trace.fail("诊断事件超2048");
        return None;
    }
    let metadata = metadata();
    let mut span = Span {
        trace,
        id,
        group,
        kind,
        metadata,
        artifacts: Vec::new(),
        begin: trace.now(),
    };
    hlsl::begin(&span);
    span.restart();
    Some(span)
}
impl Span {
    fn restart(&mut self) {
        self.begin = self.trace.now();
    }
    fn artifact(&mut self, suffix: &str, bytes: &[u8]) {
        let name = format!("event-{}-{}.{}", std::process::id(), self.id, suffix);
        if self.trace.write(&name, bytes) {
            self.artifacts.push(json!({
            "path":name,"bytes":bytes.len(),"sha256":format!("{:x}",Sha256::digest(bytes)) }));
        }
    }
}
pub(in crate::canvas_wgpu::scene) fn finish(
    span: Option<Span>,
    returned_ok: bool,
    detail: impl FnOnce() -> Value,
) {
    let Some(mut span) = span else {
        return;
    };
    let end = span.trace.now();
    let elapsed = end.saturating_sub(span.begin);
    let hlsl = hlsl::finish(&mut span);
    let row = json!({"schema":"XOR_SURFACE_COLD_TRACE_V1","process_id":std::process::id(),
        "thread":format!("{:?}",std::thread::current().id()),"event_id":span.id,"group_id":span.group,
        "kind":span.kind,"begin_relative_ns":span.begin,"end_relative_ns":end,"cpu_ns":elapsed,
        "returned_ok":returned_ok,"metadata":span.metadata,"detail":detail(),"artifacts":span.artifacts,"hlsl":hlsl,
        "observation_failed":span.trace.failed.load(Ordering::Relaxed)});
    match serde_json::to_vec(&row) {
        Ok(bytes) => {
            span.trace.write(
                &format!("event-{}-{}.json", std::process::id(), span.id),
                &bytes,
            );
        }
        Err(error) => span.trace.fail(error),
    }
}
pub(in crate::canvas_wgpu::scene) fn group(metadata: impl FnOnce() -> Value) -> Option<u64> {
    let span = begin_api("group", None, metadata)?;
    let id = span.id;
    finish(Some(span), true, || Value::Null);
    Some(id)
}
pub(in crate::canvas_wgpu::scene) fn marker(metadata: impl FnOnce() -> Value) {
    finish(begin_api("marker", None, metadata), true, || Value::Null);
}
/// 仅进程内观察token；不强持句柄，不作为编译摘要，离线关联歧义必须拒绝。
pub(in crate::canvas_wgpu::scene) fn shader(shader: &wgpu::ShaderModule) -> Value {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    shader.hash(&mut hash);
    json!({"hash":hash.finish(),"debug":format!("{shader:?}")})
}
pub(super) struct ScopeProbe {
    span: Option<Span>,
    phases: [Option<Value>; 4],
    count: usize,
}
impl ScopeProbe {
    pub(super) fn begin(stage: &'static str) -> Self {
        Self {
            span: begin_api("scope", None, || json!({"stage":stage})),
            phases: std::array::from_fn(|_| None),
            count: 0,
        }
    }
    pub(super) fn start(&self) -> Option<Instant> {
        self.span.as_ref().map(|_| Instant::now())
    }
    pub(super) fn record(&mut self, name: &'static str, start: Option<Instant>) {
        if let (Some(span), Some(start)) = (&self.span, start) {
            let ns: u64 = start.elapsed().as_nanos().try_into().unwrap_or(u64::MAX);
            let end = span.trace.now();
            if self.count < self.phases.len() {
                self.phases[self.count] = Some(
                    json!({"name":name,"begin_relative_ns":end.saturating_sub(ns),
                    "end_relative_ns":end,"cpu_ns":ns}),
                );
                self.count += 1;
            } else {
                span.trace.fail("原Scope阶段数超过4");
            }
        }
    }
    pub(super) fn finish(self, ok: bool, error: impl FnOnce() -> Value) {
        finish(self.span, ok, || {
            json!({"phases":self.phases.into_iter().flatten().collect::<Vec<_>>(),
            "scope_error":error()})
        });
    }
}
