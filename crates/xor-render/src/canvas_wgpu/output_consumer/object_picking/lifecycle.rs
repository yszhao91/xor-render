//! 原单击队列的配置、退休与输出请求装配。
use super::*;

impl CanvasObjectPickQueue {
    /// 创建/重建renderer后重新按同一真实Device限制准入；不提高设备或业务预算。
    pub fn configure(
        &mut self,
        context: &xor_gpu::GpuContext,
        renderer: &WgpuCanvasRenderer,
        config: &crate::production::ProductionRendererConfig,
        extent: [u32; 2],
    ) {
        let same_context = self
            .context
            .as_ref()
            .and_then(|old| old.upgrade())
            .zip(renderer.gpu_context.as_ref())
            .is_some_and(|(old, current)| std::sync::Arc::ptr_eq(&old, current));
        // 普通资产入口不提升scene_revision；源几何/Alpha资源改版仍须淘汰旧点击。
        if !same_context || renderer.assets_dirty {
            self.reset();
        }
        self.context = renderer.gpu_context.as_ref().map(std::sync::Arc::downgrade);
        let reused = same_context
            && budget::reusable(
                self.current.as_ref(),
                self.last_output_submitted,
                renderer.diagnostics(),
                renderer.scene_revision(),
                extent,
            );
        self.unavailable =
            admission::unsupported(context, renderer, config.scene_msaa.sample_count())
                .or_else(|| budget::unsupported(renderer.diagnostics(), config, extent, reused));
    }

    /// 文档、设备或焦点退休。旧映射完成之前仍占唯一在途槽。
    pub fn reset(&mut self) {
        self.sequence = self.sequence.checked_add(1).expect("对象拾取输入序号溢出");
        self.latest = None;
        self.encoded = None;
        self.current = None;
        self.last_output_submitted = false;
        self.requested_this_frame = false;
    }

    /// 外部UI新输入可立即使旧命中失效，避免回调抢先于下一次输入消费。
    pub fn invalidate_inputs(&mut self, inputs: &[CanvasPointerInput]) {
        if inputs
            .iter()
            .any(|input| input.phase == crate::canvas::CanvasPointerPhase::Down)
        {
            self.reset();
        }
    }

    /// 是否还须驱动旧回调或最新请求；不是GPU已完成标志。
    pub fn is_pending(&self) -> bool {
        self.latest.is_some() || self.encoded.is_some() || self.in_flight.is_some()
    }

    /// 仅报告实际最近选择的路线，CPU回退从不标成GPU。
    pub fn last_route(&self) -> Option<CanvasObjectPickRoute> {
        self.last_route
    }

    /// 本次实际render请求是否额外包含队列要求的ID；Surface获取失败不能沿旧值重试。
    pub fn requested_this_frame(&self) -> bool {
        self.requested_this_frame
    }

    /// 即使Surface暂停，也以非阻塞方式驱动唯一旧Device回调。
    pub fn poll(&self) {
        if let Some(flight) = &self.in_flight {
            let _ = flight.device.poll(wgpu::PollType::Poll);
        }
    }

    /// 只在有等待查询的view请求整数ID；其余作者附件需求保持原值。
    pub fn request_outputs(&mut self, views: &mut [RenderCanvasRequest]) {
        self.current = None;
        self.last_output_submitted = false;
        self.requested_this_frame = false;
        let request = self
            .latest
            .as_ref()
            .or_else(|| self.in_flight.as_ref().map(|flight| &flight.request));
        let request = request.filter(|request| request.sequence == self.sequence);
        let Some(view) =
            request.and_then(|request| views.iter_mut().find(|view| view.id == request.view.id))
        else {
            return;
        };
        view.auxiliary_outputs.object_id = true;
        self.requested_this_frame = true;
    }
}
