//! 仅观测锁版HAL真实所选入口HLSL；临时缓冲不参与Shader身份、缓存或GPU寿命。
use super::{Span, Trace};
use serde_json::{json, Value};
use std::{
    fmt,
    sync::{Mutex, MutexGuard, OnceLock},
    thread::ThreadId,
};
const TARGET: &str = "wgpu_hal::dx12::device";
const PREFIX: &str = "Naga generated shader for ";
const MAX_PIPELINES: u32 = 24; // 六个原增量窗合计；已留原件实际为22，不是每窗24。
const MAX_SOURCE: usize = 1024 * 1024;
const MAX_TOTAL: u64 = 16 * 1024 * 1024;
static STATE: OnceLock<Option<Mutex<State>>> = OnceLock::new();
static LOGGER: HlslLogger = HlslLogger;
#[derive(Clone, Copy)]
struct Window {
    attributes: bool,
    stage: u64,
    thread: ThreadId,
}
#[derive(Clone, Copy)]
struct Scope {
    id: u64,
    window: Window,
}
struct Message {
    text: String,
    source_start: usize,
}
struct Pipeline {
    id: u64,
    scope: Scope,
    names: [String; 2],
    messages: [Option<Message>; 2],
}
#[derive(Default)]
struct State {
    armed: Option<Window>,
    scope: Option<Scope>,
    pipeline: Option<Pipeline>,
    pipelines: u32,
    bytes: u64,
    window_mask: u8,
}
fn state(trace: &Trace) -> Option<&'static Mutex<State>> {
    STATE
        .get_or_init(|| {
            if std::env::var("XOR_XSL_COLD_HLSL").as_deref() != Ok("1") {
                return None;
            }
            if log::STATIC_MAX_LEVEL < log::LevelFilter::Debug {
                trace.fail("log静态级别不含Debug，不能捕获真实HLSL");
                return None;
            }
            if let Err(error) = log::set_logger(&LOGGER) {
                trace.fail(format_args!("已有log Logger，不能替换：{error}"));
                return None;
            }
            log::set_max_level(log::LevelFilter::Debug);
            Some(Mutex::new(State::default()))
        })
        .as_ref()
}
fn lock(trace: &Trace) -> Option<MutexGuard<'static, State>> {
    match state(trace)?.lock() {
        Ok(state) => Some(state),
        Err(error) => {
            trace.fail(error);
            None
        }
    }
}
pub(super) fn begin(span: &Span) {
    let Some(mut state) = lock(span.trace) else {
        return;
    };
    let thread = std::thread::current().id();
    match span.kind {
        "marker" if span.metadata["label"] == "raster-held-after" => {
            let (Some(attributes), Some(stage)) = (
                span.metadata["attributes"].as_bool(),
                span.metadata["stage"].as_u64(),
            ) else {
                span.trace.fail("原raster marker缺字段");
                return;
            };
            if !(1..=3).contains(&stage) {
                span.trace.fail("原raster marker阶段不在1..3");
                return;
            }
            let bit = 1 << (stage - 1 + if attributes { 3 } else { 0 });
            if state.window_mask & bit != 0 || state.armed.is_some() || state.scope.is_some() {
                span.trace.fail("HLSL选窗重复或重入");
                return;
            }
            state.window_mask |= bit;
            state.armed = Some(Window {
                attributes,
                stage,
                thread,
            });
        }
        "scope" => {
            if let Some(window) = state.armed.take() {
                if window.thread != thread || state.scope.is_some() {
                    span.trace.fail("HLSL选窗跨线程或嵌套");
                    return;
                }
                state.scope = Some(Scope {
                    id: span.id,
                    window,
                });
            }
        }
        "pipeline" => {
            let Some(scope) = state.scope.filter(|s| s.window.thread == thread) else {
                return;
            };
            if state.pipeline.is_some() || state.pipelines >= MAX_PIPELINES {
                span.trace.fail("HLSL PSO重入或六窗合计超过24");
                return;
            }
            let (Some(fragment), Some(vertex)) = (
                span.metadata["fragment_entry"].as_str(),
                span.metadata["vertex_entry"].as_str(),
            ) else {
                span.trace.fail("PSO入口事实缺失");
                return;
            };
            state.pipelines += 1;
            state.pipeline = Some(Pipeline {
                id: span.id,
                scope,
                names: [fragment.into(), vertex.into()],
                messages: [None, None],
            });
        }
        _ => {}
    }
}
/// 由原finish停下API时钟后调用；此后才计算SHA/落盘，复制日志仍是观测扰动。
pub(super) fn finish(span: &mut Span) -> Value {
    let Some(mut state) = lock(span.trace) else {
        return Value::Null;
    };
    if span.kind == "scope" && state.scope.is_some_and(|s| s.id == span.id) {
        if state.pipeline.is_some() {
            span.trace.fail("HLSL Scope关闭前PSO未结束");
        }
        state.scope = None;
        return json!({"selected_scope":true,"pipelines_total":state.pipelines,
            "source_bytes_total":state.bytes,"window_mask":state.window_mask});
    }
    if span.kind != "pipeline" || !state.pipeline.as_ref().is_some_and(|p| p.id == span.id) {
        return Value::Null;
    }
    let Some(pipeline) = state.pipeline.take() else {
        return Value::Null;
    };
    drop(state);
    let complete = pipeline.messages.iter().all(Option::is_some);
    if !complete {
        span.trace.fail("真实所选入口HLSL缺失Fragment或Vertex");
    }
    let mut sources = Vec::new();
    for (index, message) in pipeline.messages.into_iter().enumerate() {
        let Some(message) = message else {
            continue;
        };
        let (stage, suffix) = if index == 0 {
            ("Fragment", "fragment.hlsl")
        } else {
            ("Vertex", "vertex.hlsl")
        };
        let source = &message.text.as_bytes()[message.source_start..];
        span.artifact(suffix, source);
        sources.push(json!({"stage":stage,"entry_point_debug":format!("{:?}",pipeline.names[index]),
            "bytes":source.len(),"artifact_path":format!("event-{}-{}.{suffix}",std::process::id(),span.id)}));
    }
    json!({"scope_event_id":pipeline.scope.id,"complete":complete,
        "window":{"attributes":pipeline.scope.window.attributes,"stage":pipeline.scope.window.stage},
        "source_position":"HAL29.0.1 post-writer/pre-cache-lookup","sources":sources})
}
struct Bounded(String);
impl fmt::Write for Bounded {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        if self
            .0
            .len()
            .checked_add(value.len())
            .is_none_or(|n| n > MAX_SOURCE + 512)
        {
            return Err(fmt::Error);
        }
        self.0
            .try_reserve_exact(value.len())
            .map_err(|_| fmt::Error)?;
        self.0.push_str(value);
        Ok(())
    }
}
struct HlslLogger;
impl log::Log for HlslLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.target() == TARGET && metadata.level() == log::Level::Debug
    }
    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let Some(trace) = super::TRACE.get().and_then(Option::as_ref) else {
            return;
        };
        let Some(state) = STATE.get().and_then(Option::as_ref) else {
            return;
        };
        let Ok(mut state) = state.lock() else {
            trace.fail("HLSL日志锁已poison");
            return;
        };
        let Some(pipeline) = state.pipeline.as_ref() else {
            return;
        };
        if pipeline.scope.window.thread != std::thread::current().id() {
            return;
        }
        let mut text = Bounded(String::new());
        if fmt::write(&mut text, *record.args()).is_err() {
            trace.fail("HLSL日志超过有界容量或分配失败");
            return;
        }
        if !text.0.starts_with(PREFIX) {
            return;
        }
        // 逐字核官方日志头与实际PSO入口，不从任意消息猜Stage或重新生成HLSL。
        let matched = ["Fragment", "Vertex"]
            .iter()
            .enumerate()
            .find_map(|(index, stage)| {
                let header = format!("{PREFIX}{:?} at {stage}:\n", pipeline.names[index]);
                text.0.starts_with(&header).then_some((index, header.len()))
            });
        let Some((index, source_start)) = matched else {
            trace.fail("HAL日志入口/Stage不匹配实际PSO");
            return;
        };
        let bytes = (text.0.len() - source_start) as u64;
        if bytes == 0 || bytes > MAX_SOURCE as u64 || pipeline.messages[index].is_some() {
            trace.fail("HAL HLSL为空/超过1MiB/同Stage重复");
            return;
        }
        let Some(total) = state.bytes.checked_add(bytes).filter(|n| *n <= MAX_TOTAL) else {
            trace.fail("六窗HLSL源码合计超过16MiB");
            return;
        };
        state.bytes = total;
        if let Some(pipeline) = state.pipeline.as_mut() {
            pipeline.messages[index] = Some(Message {
                text: text.0,
                source_start,
            });
        }
    }
    fn flush(&self) {}
}
