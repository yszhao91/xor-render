//! 显式诊断feature入口；等待仅用于专项读回，不能放进GUI逐帧路径。
pub use super::scene::material_probe::{
    TerrainMaterialProbeCapture, TerrainMaterialProbeQuad, TerrainMaterialProbeQuadCapture,
    TerrainMaterialProbeRequest,
};

impl super::WgpuCanvasRenderer {
    /// 借本Renderer的原设备/成功资源，同步读取至多8个quad。
    /// 这是同源只读重求值，不能证明原Main在这些像素实际选择了相同bit。
    /// 不执行作者修改、资源收集或额度提升；&self持有原票据直到GPU读回结束。
    pub fn probe_terrain_material(
        &self,
        request: &TerrainMaterialProbeRequest,
    ) -> Result<TerrainMaterialProbeCapture, String> {
        if cfg!(target_arch = "wasm32") {
            return Err(
                "此诊断入口需要原生阻塞读回；浏览器请使用异步附件读回，不能阻塞事件循环".into(),
            );
        }
        if self.scene_dirty
            || self.assets_dirty
            || self.texture_residency_dirty
            || !self.pending_instances.is_empty()
        {
            return Err("材质诊断只允许已完成准备的成功Renderer".into());
        }
        let context = self
            .gpu_context
            .as_ref()
            .ok_or("材质诊断需要原GpuContext工厂设备")?;
        context.ensure_available().map_err(|e| e.to_string())?;
        super::scene::material_probe::capture(&self.scene, context, request)
    }
}
