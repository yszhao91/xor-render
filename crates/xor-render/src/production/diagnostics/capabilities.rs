//! 实际设备与Shader合同版本，不以模块存在宣称能力完成。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RendererCapabilities {
    pub hdr_format: String,
    pub shadows: bool,
    pub bloom: bool,
    pub gpu_timestamps: bool,
    /// 当前设备已创建 GPU 可见性/间接管线；CAD、阴影和混色边线仍为直接路径。
    #[serde(default)]
    pub gpu_visibility: bool,
    /// 当前设备实际创建了空间遍历入口；不表示 LOD/HZB/HLOD 完成。
    #[serde(default)]
    pub gpu_spatial_visibility: bool,
    /// 实际创建的 Shader 实例数据入口；空字符串表示旧报告没有记录该事实。
    #[serde(default)]
    pub instance_data_access: String,
    /// CPU/WGSL 实例布局版本，0 表示尚未初始化或历史报告未记录。
    #[serde(default)]
    pub instance_abi_version: u32,
    /// 逐视图Uniform语义版本；0表示历史未记录，2定义正交标志。
    #[serde(default)]
    pub scene_uniform_abi_version: u32,
    /// HDR附件存储单位版本；2为1/64，0表示历史未记录。
    #[serde(default)]
    pub hdr_encoding_version: u32,
    /// 材质参数语义版本；2定义flags.w的覆盖规则，0表示历史未记录。
    #[serde(default)]
    pub material_parameter_abi_version: u32,
    /// 材质采样48B/binding7的独立ABI；旧报告缺失表示未知。
    #[serde(default)]
    pub material_sampling_abi_version: u32,
    pub degradations: Vec<String>,
    /// 当前设备实际启用逐实例LOD管线；不宣称滞回/阴影LOD/HISM融合完成。
    #[serde(default)]
    pub gpu_mesh_lod: bool,
    /// 实际启用连续兼容目录的多绘制API；后端仍可按设备限额拆分。
    #[serde(default)]
    pub gpu_multi_draw: bool,
    /// 实际获准的GPU计数绘制策略；不代表本帧已经编码、呈现或GPU完成。
    #[serde(default)]
    pub gpu_multi_draw_count: bool,
    /// 本renderer获准的每次Count最大命令数，0表示未获准或历史未知。
    /// 不是GPU活动条目数，也不是全Device硬件上限为0。
    #[serde(default)]
    pub multi_draw_count_max_commands: u32,
}

impl Default for RendererCapabilities {
    fn default() -> Self {
        Self {
            hdr_format: "Rgba16Float".into(),
            shadows: true,
            bloom: true,
            gpu_timestamps: false,
            gpu_visibility: false,
            gpu_spatial_visibility: false,
            instance_data_access: "uninitialized".into(),
            instance_abi_version: 0,
            scene_uniform_abi_version: 0,
            hdr_encoding_version: 0,
            material_parameter_abi_version: 0,
            material_sampling_abi_version: 0,
            degradations: Vec::new(),
            gpu_mesh_lod: false,
            gpu_multi_draw: false,
            gpu_multi_draw_count: false,
            multi_draw_count_max_commands: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn historical_reports_do_not_claim_new_shader_contracts() {
        let report = r#"{"hdr_format":"Rgba16Float","shadows":true,"bloom":true,"gpu_timestamps":false,"degradations":[]}"#;
        let old: RendererCapabilities = serde_json::from_str(report).unwrap();
        assert!(!old.gpu_mesh_lod);
        assert!(!old.gpu_multi_draw);
        assert!(!old.gpu_multi_draw_count);
        assert_eq!(old.multi_draw_count_max_commands, 0);
        assert_eq!(old.scene_uniform_abi_version, 0);
        assert_eq!(old.hdr_encoding_version, 0);
        assert_eq!(old.instance_abi_version, 0);
        assert_eq!(old.material_parameter_abi_version, 0);
        assert_eq!(old.material_sampling_abi_version, 0);
    }
}
