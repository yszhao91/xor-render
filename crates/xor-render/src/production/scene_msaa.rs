//! 场景几何覆盖采样；与宿主UI输出采样及Tone后的空间AA分别配置。

/// 编辑器、游戏和CAD共用的主图多重采样方式。
///
/// 三个4×模式均需要实际设备支持HDR颜色、深度及颜色resolve。
/// 主图背景、表面、透明和边线使用4×附件，通道结束时解析到1×HDR；
/// Bloom/Tone/FXAA继续读单采样颜色，阴影与M1遮挡producer保持独立1×。
/// 常规模式改善几何轮廓；逐样本 PBR 还在内置表面不同样本位置判定纹理遮罩。
/// 所有模式均保持阴影采样、深度/ID解析及独立时序抗锯齿配置的原有行为。
/// 配置在构造后固定；新增附件受原全活版本预算（默认1GiB）约束，不自动扩大额度。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SceneMsaaMode {
    /// 保留原单采样场景，不分配多采样颜色附件。
    #[default]
    Disabled,
    /// 已获准设备上的真实4×场景几何覆盖；不改变外部宿主附件采样数。
    Msaa4x,
    /// 内置 PBR 表面以各个样本的位置读取 UV，设备须支持逐样本着色。
    Msaa4xSampledPbr,
    /// 内置PBR的位置、法线、UV、顶点色及TBN共同在硬件样本处插值/着色。
    /// 保留旧UV遮罩模式；需要逐样本着色能力，不改变作者材质或附件采样数。
    Msaa4xSampleShading,
}

impl SceneMsaaMode {
    /// 真实主图颜色与深度必须共同使用的采样数，不由外部输出推导。
    pub const fn sample_count(self) -> u32 {
        match self {
            Self::Disabled => 1,
            Self::Msaa4x | Self::Msaa4xSampledPbr | Self::Msaa4xSampleShading => 4,
        }
    }

    /// UV遮罩与完整表面模式都要求设备支持真实逐样本片元执行。
    pub const fn uses_sample_shading(self) -> bool {
        matches!(self, Self::Msaa4xSampledPbr | Self::Msaa4xSampleShading)
    }
}
