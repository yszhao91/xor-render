//! 原生与浏览器共用的GPU创建错误收集；不持有或发布业务候选。
use std::{error::Error, fmt};

/// 一次创建批的Validation/Internal/OOM；私有字段保证失败至少有一个原始错误。
#[derive(Debug)]
pub struct GpuValidationError {
    errors: Vec<wgpu::Error>,
}

impl GpuValidationError {
    /// 按Validation、Internal、OOM优先级借用全部实际报告。
    pub fn errors(&self) -> &[wgpu::Error] {
        &self.errors
    }

    /// 保持原生宿主已有单错误接口；需要完整诊断的调用方使用errors或Display。
    pub fn into_primary(self) -> wgpu::Error {
        self.errors
            .into_iter()
            .next()
            .expect("失败报告至少含一个GPU错误")
    }
}

impl fmt::Display for GpuValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, error) in self.errors.iter().enumerate() {
            if index != 0 {
                writeln!(f)?;
            }
            write!(f, "{error}")?;
        }
        Ok(())
    }
}
impl Error for GpuValidationError {}

/// 创建批作用域；begin与finish之间只做同步资源创建，不能跨await交错其它批次。
/// finish在第一次让出执行权之前弹出全部作用域，随后异步收集错误。
/// 调用方须保持候选私有，只有finish成功后才允许发布；本类型不代替设备丢失检查。
#[must_use = "必须等待finish确认GPU创建结果；丢弃守卫不构成成功验证"]
pub struct GpuErrorScope {
    // 字段顺序也保证未finish便丢弃时按内层到外层释放原wgpu守卫。
    validation: wgpu::ErrorScopeGuard,
    internal: wgpu::ErrorScopeGuard,
    oom: wgpu::ErrorScopeGuard,
}

impl GpuErrorScope {
    /// 在同一个真实设备上按既有顺序捕获三类错误。
    pub fn begin(device: &wgpu::Device) -> Self {
        let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        Self {
            validation,
            internal,
            oom,
        }
    }

    /// 浏览器等待Promise，原生使用同一实现；任意失败都保持错误原貌。
    pub async fn finish(self) -> Result<(), GpuValidationError> {
        self.finish_observed(|_, _| {}).await
    }

    /// 复用调用方已有诊断；布尔值true/false表示每段等待的开始/结束，不新增时钟。
    /// 弹出动作在首段内完成，后两段记录对应future的等待，不把墙钟当GPU执行时间。
    pub async fn finish_observed(
        self,
        mut observe: impl FnMut(&'static str, bool),
    ) -> Result<(), GpuValidationError> {
        observe("validation_pop_wait", true);
        let validation = self.validation.pop();
        let internal = self.internal.pop();
        let oom = self.oom.pop();
        let validation = validation.await;
        observe("validation_pop_wait", false);
        observe("internal_pop_wait", true);
        let internal = internal.await;
        observe("internal_pop_wait", false);
        observe("oom_pop_wait", true);
        let oom = oom.await;
        observe("oom_pop_wait", false);
        let errors: Vec<_> = [validation, internal, oom].into_iter().flatten().collect();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(GpuValidationError { errors })
        }
    }
}
