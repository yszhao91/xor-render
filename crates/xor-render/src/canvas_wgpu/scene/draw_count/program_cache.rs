//! 单renderer最多一套程序；只在真实联合准入成功的安装点触发首用。
use super::compute::DrawCountProgram;
use std::sync::Arc;
use xor_gpu::GpuContext;

#[derive(Clone)]
pub(in crate::canvas_wgpu::scene) struct DrawCountProgramCache {
    context: Arc<GpuContext>,
    current: Option<Arc<DrawCountProgram>>,
    #[cfg(test)]
    creation_count: u64,
    #[cfg(test)]
    last_creation_cpu_ns: u64,
}

impl DrawCountProgramCache {
    pub(in crate::canvas_wgpu::scene) fn is_prepared(&self) -> bool {
        self.current.is_some()
    }

    /// 只保留原闭合设备域；NoRender/额度拒绝前不组装Shader或创建布局/PSO。
    pub(in crate::canvas_wgpu::scene) fn new(context: &Arc<GpuContext>) -> Self {
        Self {
            context: Arc::clone(context),
            current: None,
            #[cfg(test)]
            creation_count: 0,
            #[cfg(test)]
            last_creation_cpu_ns: 0,
        }
    }

    /// 调用点已获得全部资源额度并核对实际producer；不接受外部设备或cache key。
    pub(in crate::canvas_wgpu::scene) fn get_or_create(&mut self) -> Arc<DrawCountProgram> {
        if let Some(program) = &self.current {
            #[cfg(test)]
            {
                self.last_creation_cpu_ns = 0;
            }
            return Arc::clone(program);
        }
        #[cfg(test)]
        let started = web_time::Instant::now();
        let program = Arc::new(DrawCountProgram::new(Arc::clone(&self.context)));
        #[cfg(test)]
        {
            // 次数表示本代码实际调用的程序创建；不冒称驱动底层编译次数。
            self.creation_count = self.creation_count.checked_add(1).expect("程序计数溢出");
            self.last_creation_cpu_ns =
                u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX);
        }
        self.current = Some(Arc::clone(&program));
        program
    }

    /// 提交只消费预热完成的同一程序；不覆盖此次创建的实际CPU耗时。
    pub(in crate::canvas_wgpu::scene) fn get_prepared(&self) -> Arc<DrawCountProgram> {
        Arc::clone(self.current.as_ref().expect("Count提交前已预热程序"))
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn program_creation_count(&self) -> u64 {
        self.creation_count
    }

    /// 最近一次get的新程序创建成本；复用返回0，不把历史冷耗时算入热帧。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn last_creation_cpu_ns(&self) -> u64 {
        self.last_creation_cpu_ns
    }

    /// 专项对照恢复E59每次replacement创建行为；仅清缓存，不破坏旧owner。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn reset_current(&mut self) {
        self.current = None;
        self.last_creation_cpu_ns = 0;
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_snapshot(
        &self,
    ) -> Option<super::observation::DrawCountProgramSnapshot> {
        self.current
            .as_ref()
            .map(super::observation::DrawCountProgramSnapshot::new)
    }
}
