//! 未来scene来源借原已准入写集合，Clean返回空切片。
use super::{SceneUpdatePlan, UpdateKind};
use crate::canvas_wgpu::scene::SceneRenderer;
use crate::canvas_wgpu::scene::mesh::SceneInstance;
impl SceneUpdatePlan {
    /// 只借原稀疏未来写；不克隆完整材质表，不造第二参数权威。
    pub(in crate::canvas_wgpu::scene) fn glass_material_writes(
        &self,
    ) -> &[(
        u32,
        crate::canvas_wgpu::scene::materials::MaterialParameters,
    )] {
        match &self.kind {
            UpdateKind::FullInstances(p) => p.glass_material_writes(),
            UpdateKind::Delta(p) => p.glass_material_writes(),
            _ => &[],
        }
    }
    pub(in crate::canvas_wgpu::scene) fn glass_material_parameters(
        &self,
        current: &SceneRenderer,
        draw: u32,
    ) -> Option<crate::canvas_wgpu::scene::materials::MaterialParameters> {
        let mesh = self.mesh(current);
        // Full/Attributes冷参数目录仍在；Storage提交后只借当前持久GPU Scene表。
        mesh.instance_materials
            .get(draw as usize)
            .and_then(|slot| mesh.material_parameters.get(*slot as usize))
            .copied()
            .or_else(|| current.instance_buffers.material_parameters_for_draw(draw))
    }

    pub(in crate::canvas_wgpu::scene) fn glass_graph_buffers(
        &self,
        current: &SceneRenderer,
    ) -> std::sync::Arc<[crate::production::GlassGraphBuffer]> {
        if let Some(p) = &self.residency_bindings {
            return p.glass_graph_buffers();
        }
        match &self.kind {
            UpdateKind::Full(p) => p.glass_graph_buffers(),
            _ => current
                .materials
                .as_ref()
                .expect("同版材质cache")
                .glass_graph_buffers(),
        }
    }
    pub(in crate::canvas_wgpu::scene) fn glass_instance_writes(&self) -> &[(u32, SceneInstance)] {
        match &self.kind {
            UpdateKind::FullInstances(p) => p.glass_instance_writes(),
            UpdateKind::Delta(p) => p.glass_instance_writes(),
            _ => &[],
        }
    }
}
