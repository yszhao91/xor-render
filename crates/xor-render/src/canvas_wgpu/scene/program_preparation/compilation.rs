//! 复用 xor-gpu 三类错误作用域；本层只持候选、映射错误与记录 CPU wall。
use crate::canvas_wgpu::{initialization::timing::CreationTiming, CanvasRenderError};
use web_time::Instant;
#[cfg(test)]
mod test_loss;

trait ScopeObserver {
    fn start(&self) -> Option<Instant> {
        None
    }
    fn record(&mut self, _name: &'static str, _start: Option<Instant>) {}
}
impl ScopeObserver for () {}
#[cfg(test)]
impl ScopeObserver for super::test_observation::ScopeProbe {
    fn start(&self) -> Option<Instant> {
        super::test_observation::ScopeProbe::start(self)
    }
    fn record(&mut self, name: &'static str, start: Option<Instant>) {
        super::test_observation::ScopeProbe::record(self, name, start);
    }
}

impl ScopeObserver for CreationTiming {
    fn start(&self) -> Option<Instant> {
        CreationTiming::start(self)
    }
    fn record(&mut self, name: &'static str, start: Option<Instant>) {
        let kind = if name == "push" {
            "error_scope_push"
        } else {
            "error_scope_pop_wait"
        };
        self.factory_record("checked_total", "checked_scopes", kind, name, start);
    }
}

/// 全部错误作用域完成前候选保持私有；失败不会发布资源。
pub(in crate::canvas_wgpu) async fn checked_async<T>(
    device: &wgpu::Device,
    stage: &'static str,
    create: impl FnOnce() -> T,
) -> Result<T, CanvasRenderError> {
    #[cfg(test)]
    {
        let mut observer = super::test_observation::ScopeProbe::begin(stage);
        let result = checked_with(device, stage, &mut observer, |_| create()).await;
        observer.finish(result.is_ok(), || {
            serde_json::json!(result.as_ref().err().map(|e| format!("{e:?}")))
        });
        result
    }
    #[cfg(not(test))]
    {
        checked_with(device, stage, &mut (), |_| create()).await
    }
}

/// 仅单次构造借同一CreationTiming；不拥有计时器或改变scope结束顺序。
pub(in crate::canvas_wgpu) async fn checked_profiled_async<T>(
    device: &wgpu::Device,
    stage: &'static str,
    timing: &mut CreationTiming,
    create: impl FnOnce(&mut CreationTiming) -> T,
) -> Result<T, CanvasRenderError> {
    checked_with(device, stage, timing, create).await
}

async fn checked_with<T, O: ScopeObserver>(
    device: &wgpu::Device,
    stage: &'static str,
    observer: &mut O,
    create: impl FnOnce(&mut O) -> T,
) -> Result<T, CanvasRenderError> {
    let stamp = observer.start();
    let scope = xor_gpu::GpuErrorScope::begin(device);
    observer.record("push", stamp);
    let candidate = create(observer);
    let mut stamp = None;
    let validation = scope
        .finish_observed(|name, beginning| {
            if beginning {
                stamp = observer.start();
            } else {
                observer.record(name, stamp.take());
            }
        })
        .await;
    #[cfg(test)]
    test_loss::after_scope(stage);
    match validation {
        Ok(()) => Ok(candidate),
        Err(error) => {
            drop(candidate);
            Err(CanvasRenderError::ProgramPreparationFailed {
                stage,
                reason: error.to_string(),
            })
        }
    }
}

/// 原测试故障细节仅机械移出staging；仍由原一次性fault控制。
#[cfg(test)]
pub(in crate::canvas_wgpu) fn inject_validation_fault(device: &wgpu::Device, fault: bool) {
    if fault {
        // 故障只存在测试构建；实际Device WGSL验证器与实际Scope报告错误。
        let _invalid_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor program transaction validation fault"),
            source: wgpu::ShaderSource::Wgsl("invalid wgsl transaction fault".into()),
        });
    }
}

/// 仅测原候选发布顺序/丢弃；不是实际耗尽全局身份计数器，也不修改它。
#[cfg(test)]
impl crate::canvas_wgpu::scene::SceneRenderer {
    /// 只在本线程指定作用域完成后销毁真实设备；不伪造回调或改生产判断。
    pub(in crate::canvas_wgpu) fn test_destroy_after_program_scope(
        stage: &'static str,
        context: std::sync::Arc<xor_gpu::GpuContext>,
    ) -> test_loss::DeviceLossHook {
        test_loss::install(stage, context)
    }

    pub(in crate::canvas_wgpu) fn test_check_program_final_admission(
        &mut self,
    ) -> Result<(), CanvasRenderError> {
        if std::mem::take(&mut self.test_fail_program_identity) {
            Err(CanvasRenderError::SceneIdentityScopeExhausted)
        } else {
            Ok(())
        }
    }
}
