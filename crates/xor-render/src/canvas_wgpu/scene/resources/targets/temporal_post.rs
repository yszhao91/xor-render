//! 同次不可变候选HDR进入原Bloom/Tone消费者；附件复用不能沿用上一候选BG。
use crate::canvas_wgpu::scene::SceneRenderer;

impl SceneRenderer {
    /// 调用者只在实际Render及颜色计划commit后执行；默认稳定帧不创建额外BG。
    pub(in crate::canvas_wgpu) fn prepare_post_color_bindings(&mut self, device: &wgpu::Device) {
        let color = self.temporal_color_bindings();
        let temporal_color = color.is_some();
        let Some(existing) = self.target_bindings.as_ref() else {
            return;
        };
        let author_color = self.author_post.output_allocation();
        if !temporal_color
            && !existing.temporal_color
            && author_color.is_none()
            && !existing.author_color
        {
            return;
        }
        let targets = self.targets.as_ref().expect("有效Render已安装同版附件");
        let post = if let Some(author) = author_color {
            self.post
                .bindings_with_author_color(device, targets, author)
        } else {
            self.post.bindings_with_color(device, targets, color)
        };
        let binding = self.target_bindings.as_mut().expect("有效附件BG已安装");
        binding.post = post;
        binding.temporal_color = temporal_color;
        binding.author_color = author_color.is_some();
    }
}
