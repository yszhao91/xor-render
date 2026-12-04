//! 内部软深度请求不改变公开作者AOV；CAD不接游戏粒子效果。
use super::FrameViewsPlan;
impl FrameViewsPlan {
    pub(in crate::canvas_wgpu) fn with_particle_depth(
        mut self,
        emitters: &[crate::canvas_scene::CanvasParticleEmitter],
        requests: &[crate::canvas::RenderCanvasRequest],
        extent: [u32; 2],
    ) -> Result<Self, crate::canvas_wgpu::CanvasRenderError> {
        if !emitters.is_empty() {
            // 内部depth也要求全部视图严格身份，不能沿旧兼容截断/重叠读别的view。
            let valid = requests
                .iter()
                .filter_map(|r| {
                    matches!(
                        r.profile,
                        crate::canvas::RenderCanvasProfile::Scene3D
                            | crate::canvas::RenderCanvasProfile::Game
                            | crate::canvas::RenderCanvasProfile::Cad
                    )
                    .then(|| r.rect.clipped(extent[0], extent[1]).map(|rect| (r, rect)))
                    .flatten()
                })
                .collect::<Vec<_>>();
            if valid.len() > 16 {
                return Err(super::invalid("", "粒子内部深度的有效视图上限16"));
            }
            for (i, (r, rect)) in valid.iter().enumerate() {
                if r.id.is_empty()
                    || valid[..i].iter().any(|(old, old_rect)| {
                        old.id == r.id || super::planning::overlaps(*old_rect, *rect)
                    })
                {
                    return Err(super::invalid(
                        &r.id,
                        "粒子内部深度要求非空唯一view及不重叠区域",
                    ));
                }
            }
        }
        for v in &mut self.views {
            if v.profile != crate::canvas::RenderCanvasProfile::Cad
                && emitters.iter().any(|e| e.layers.bits() & v.cull_mask != 0)
            {
                v.auxiliary_outputs.depth = true;
            }
        }
        Ok(self)
    }
}
