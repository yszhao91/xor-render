//! 保留原场景物理材质页和作者资源的提交凭证，组压缩不重排纹理槽。
use super::super::programs::SurfaceProducerProgram;
use crate::canvas_wgpu::{
    scene::{mesh::SceneBatch, SceneRenderer},
    uploads::FrameUploads,
};
impl SceneRenderer {
    pub(super) fn bind_surface_material(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        uploads: &mut FrameUploads<'_>,
        program: &SurfaceProducerProgram,
        batch: &SceneBatch,
        raster: u8,
        terrain_depth: bool,
    ) {
        let materials = self.materials.as_ref().expect("同版实际材质库");
        pass.set_bind_group(
            1,
            if terrain_depth {
                // 纯位置程序使用内建布局，作者控制图仅由材质阶段读取。
                materials.bind_group_with_resources(&batch.material_key, uploads)
            } else if program.retains_program(&batch.material_key, raster)
                && batch.material_key.control_key().is_none()
            {
                super::super::import_resources::bind_group(
                    materials,
                    &batch.material_key,
                    uploads,
                    super::super::import_resources::family(&batch.material_key),
                )
            } else if program.retains_program(&batch.material_key, raster)
                && batch.material_key.control_key().is_some()
            {
                materials.control_bind_group_with_resources(&batch.material_key, uploads)
            } else {
                materials.bind_group_with_resources(&batch.material_key, uploads)
            },
            &[],
        );
    }
}
