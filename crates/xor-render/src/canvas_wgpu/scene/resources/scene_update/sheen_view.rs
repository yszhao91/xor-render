//! 只借原future参数写；不扫描稳态完整材质表或重新解释作者JSON。
use super::{SceneUpdatePlan, UpdateKind};
use crate::canvas_wgpu::scene::{environment::sheen_demand, SceneRenderer};
impl SceneUpdatePlan {
    /// 原绑定族与当前/未来mesh同版；数值写不改变声明类型或绑定key。
    pub(in crate::canvas_wgpu) fn main_layer_demand(
        &self,
        current: &SceneRenderer,
        views: &crate::canvas_wgpu::views::FrameViewsPlan,
        ao: bool,
        probes: bool,
        style: crate::canvas_scene::CanvasDisplayStyle,
    ) -> crate::canvas_wgpu::scene::pipeline::MainLayerDemand {
        crate::canvas_wgpu::scene::pipeline::MainLayerDemand::from_mesh_with_reflection_probes(
            self.mesh(current),
            views,
            ao,
            probes,
            style,
        )
        .with_depth_runs(
            !current.lod_enabled
                && current
                    .visibility
                    .as_ref()
                    .and_then(|gpu| gpu.scene.as_ref())
                    .is_some_and(|scene| !scene.depth_runs.is_empty()),
        )
    }
    pub(in crate::canvas_wgpu::scene) fn sheen_draw_count(&self, current: &SceneRenderer) -> usize {
        if let UpdateKind::Full(p) = &self.kind {
            return sheen_demand::count_mesh(p.mesh());
        }
        let mut count = current.environment.sheen_scene_draw_count();
        for &(draw, future) in self.glass_material_writes() {
            let old = current
                .instance_buffers
                .material_parameters_for_draw(draw)
                .or_else(|| {
                    current
                        .mesh
                        .instance_materials
                        .get(draw as usize)
                        .and_then(|slot| current.mesh.material_parameters.get(*slot as usize))
                        .copied()
                })
                .expect("原future参数写已经核对来源draw");
            let before = usize::from(sheen_demand::declared(old));
            let after = usize::from(sheen_demand::declared(future));
            count = count
                .checked_sub(before)
                .and_then(|n| n.checked_add(after))
                .expect("原实际声明计数与同版draw写必须匹配");
        }
        count
    }
}
