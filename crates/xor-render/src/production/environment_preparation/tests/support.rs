//! 测试只阻塞实际worker；主帧API不引入这些等待器。
use super::super::*;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, Mutex,
    },
};
use web_time::{Duration, Instant};
use xor_job::JobSystem;

pub(in crate::production::environment_preparation) struct Gate {
    stage: EnvironmentPreparationStage,
    hit: AtomicBool,
    open: Mutex<bool>,
    changed: Condvar,
    panic: bool,
}
impl Gate {
    pub(super) fn new(stage: EnvironmentPreparationStage, panic: bool) -> Arc<Self> {
        Arc::new(Self {
            stage,
            hit: AtomicBool::new(false),
            open: Mutex::new(false),
            changed: Condvar::new(),
            panic,
        })
    }
    pub(super) fn release(&self) {
        *self.open.lock().unwrap() = true;
        self.changed.notify_one();
    }
    pub(super) fn wait_hit(&self) {
        wait(|| self.hit.load(Ordering::Acquire));
    }
}

pub(in crate::production::environment_preparation) fn checkpoint(
    request: &handle::RequestState,
    stage: EnvironmentPreparationStage,
) {
    let gate = request.test_gate.lock().unwrap().clone();
    let Some(gate) = gate.filter(|gate| gate.stage == stage) else {
        return;
    };
    gate.hit.store(true, Ordering::Release);
    if gate.panic {
        panic!("只在真实worker注入的准备panic");
    }
    let mut open = gate.open.lock().unwrap();
    while !*open {
        open = gate.changed.wait(open).unwrap();
    }
}
pub(super) fn attach(handle: &EnvironmentPreparationHandle, gate: &Arc<Gate>) {
    *handle.0.test_gate.lock().unwrap() = Some(gate.clone());
}
pub(super) struct ReleaseGate(pub Arc<Gate>);
impl Drop for ReleaseGate {
    fn drop(&mut self) {
        self.0.release();
    }
}
pub(super) fn wait(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !condition() {
        assert!(
            Instant::now() < deadline,
            "真实worker未在测试deadline内完成"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}
pub(super) fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../xor-asset/tests/fixtures/environment/radiance-values.hdr")
}
pub(super) fn request(revision: u64) -> EnvironmentPrepareRequest {
    let mut request = EnvironmentPrepareRequest::new(
        crate::production::EnvironmentAssetKey {
            namespace: "service".into(),
            key: "fixture".into(),
        },
        revision,
        fixture(),
    );
    request.context.max_header_bytes = 256;
    request.context.max_header_line_bytes = 128;
    request
}
pub(super) struct Harness {
    pub service: EnvironmentPreparationService,
    pub pool: Arc<JobSystem>,
}
impl Harness {
    pub(super) fn new(limit: u64) -> Self {
        let pool = Arc::new(JobSystem::new(2));
        let service = EnvironmentPreparationService::new(
            pool.clone(),
            EnvironmentPreparationConfig {
                host_budget_bytes: limit,
            },
        )
        .unwrap();
        Self { service, pool }
    }
    pub(super) fn result(&mut self) -> EnvironmentPreparedResult {
        let mut result = None;
        wait(|| match self.service.pump() {
            EnvironmentPreparationPoll::Prepared(value) => {
                result = Some(value);
                true
            }
            EnvironmentPreparationPoll::Failed { error, .. } => panic!("实际准备失败: {error}"),
            _ => false,
        });
        result.unwrap()
    }
    pub(super) fn drain(&mut self) {
        self.service.close();
        wait(|| {
            drop(self.service.pump());
            !self.service.is_pending() && self.service.diagnostics().tracked_source_count == 0
        });
        self.pool.wait_all();
    }
}
