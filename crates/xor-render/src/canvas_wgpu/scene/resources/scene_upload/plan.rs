//! 完整场景 CPU 计划；待提交资产显式传入，失败不改动现有缓存或 GPU 资源。

use std::collections::HashMap;

use super::{
    CanvasGizmoMode, CanvasRenderError, CanvasSceneSnapshot, SceneRenderer, SceneResourceBase,
    SceneResourcePlan,
};
use crate::canvas_wgpu::scene::mesh::SceneMeshAssetView;
use crate::production::{CompiledMaterialLibrary, RenderMeshAsset};

impl SceneRenderer {
    /// 完成数值、容量、材质、身份和可见性计划；不创建资源、不预留上传、不修改渲染器。
    pub(in crate::canvas_wgpu) fn plan_full_scene_resources(
        &self,
        device: &wgpu::Device,
        scene: &CanvasSceneSnapshot,
        gizmo_mode: CanvasGizmoMode,
        asset_meshes: &HashMap<String, RenderMeshAsset>,
        material_library: &CompiledMaterialLibrary,
    ) -> Result<SceneResourcePlan, CanvasRenderError> {
        self.plan_full_scene_resources_with_base(
            device,
            scene,
            gizmo_mode,
            asset_meshes,
            material_library,
            SceneResourceBase::Current,
        )
    }

    /// 固定输入和获准布局的纯计划；权威恢复不依赖旧 CPU 数值、容量或身份。
    pub(in crate::canvas_wgpu) fn plan_full_scene_resources_with_base(
        &self,
        device: &wgpu::Device,
        scene: &CanvasSceneSnapshot,
        gizmo_mode: CanvasGizmoMode,
        asset_meshes: &HashMap<String, RenderMeshAsset>,
        material_library: &CompiledMaterialLibrary,
        base: SceneResourceBase,
    ) -> Result<SceneResourcePlan, CanvasRenderError> {
        self.plan_full_scene_resources_with_assets(
            device,
            scene,
            gizmo_mode,
            SceneMeshAssetView {
                meshes: asset_meshes,
                terrains: &self.asset_terrains,
                controls: &self.asset_controls,
                lods: &self.resolved_mesh_lods,
                max_buffer_size: device.limits().max_buffer_size,
                geometry_page_bytes: self.config.geometry_page_bytes,
                geometry_prepare_limit_bytes: self.config.geometry_budget_bytes,
                lod_enabled: self.lod_enabled,
                cancel: None,
                joint_cpu_limit: None,
            },
            material_library,
            base,
            base == SceneResourceBase::AuthoritativeRebuild,
            None,
        )
    }
}
