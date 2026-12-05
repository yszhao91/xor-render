//! 三层来源与版本化配方；微高度是显式数据源，不从基础颜色推断。
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};

/// 按草地、泥土、岩石顺序的独立PBR源；Normal必须为OpenGL(+Y)。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainMaterialLayer {
    pub name: String,
    pub base_color: String,
    pub normal: String,
    /// 线性R=AO、G=Roughness、B=Metallic，V1的Alpha保持原义。
    pub arm: String,
}

/// V2微高度：三张灰度PNG的无符号8/16bit样本线性归一到[0,1]。
/// strength/transition无单位；不修改地形几何、世界海拔或碰撞。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainMaterialMicroHeight {
    pub sources: [String; 3],
    pub strength: f32,
    pub transition: f32,
}

/// 有界三层2×2atlas；V1缺省微高度，V2必须明确提供全部三层来源。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainMaterialRecipe {
    pub version: u32,
    pub layers: [TerrainMaterialLayer; 3],
    /// 包含环绕边框的单层尺寸；atlas边长为两倍。
    pub tile_size: u32,
    pub gutter: u32,
    pub meters_per_tile: [f32; 3],
    /// 图集寻址策略，三个地表层及其全部 PBR 通道共享。
    #[serde(default, skip_serializing_if = "xor_xsl::TerrainSampling::is_periodic")]
    pub terrain_sampling: xor_xsl::TerrainSampling,
    /// 混合后反照率的中、远尺度变化，省略时保留原程序身份。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_variation: Option<xor_xsl::material_graph::TerrainColorVariation>,
    /// 1-|法线.y|的岩石淡入范围。
    pub slope: [f32; 2],
    /// 世界高度（米）的岩石淡入范围。
    pub height: [f32; 2],
    /// 草泥分布尺度（米），与纹理平铺长度独立。
    pub macro_scale: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub micro_height: Option<TerrainMaterialMicroHeight>,
}

impl TerrainMaterialRecipe {
    /// 分配图像或发布资源之前验证整个配方，不接受部分V2或隐式版本升级。
    pub fn validate(&self) -> XorResult<()> {
        if let Some(variation) = self.color_variation {
            variation.validate()?;
        }
        let micro_valid = match (self.version, &self.micro_height) {
            (1, None) => true,
            (2, Some(m)) => {
                m.sources.iter().all(|s| source_key(s))
                    && m.strength.is_finite()
                    && (0.0..=1.0).contains(&m.strength)
                    && m.transition.is_finite()
                    && (1e-5..=1.0).contains(&m.transition)
            }
            _ => false,
        };
        if !micro_valid
            || !matches!(self.tile_size, 64 | 128 | 256 | 512 | 1024 | 2048)
            || self.gutter < (self.tile_size / 32).max(4)
            || self.gutter > self.tile_size / 4
            || !self.gutter.is_power_of_two()
            || self.layers.iter().any(|l| {
                l.name.is_empty()
                    || l.name.len() > 128
                    || !source_key(&l.base_color)
                    || !source_key(&l.normal)
                    || !source_key(&l.arm)
            })
            || self
                .meters_per_tile
                .iter()
                .any(|v| !v.is_finite() || *v <= 0. || *v > 10000.)
            || self
                .slope
                .iter()
                .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
            || self.slope[0] >= self.slope[1]
            || self.height.iter().any(|v| !v.is_finite())
            || self.height[0] >= self.height[1]
            || !self.macro_scale.is_finite()
            || self.macro_scale <= 0.
            || self.macro_scale > 100000.
        {
            return Err(XorError::message(
                "地形材质配方版本、明确微高度源、边框或规则无效",
            ));
        }
        Ok(())
    }
}

fn source_key(s: &str) -> bool {
    s.strip_prefix("asset:")
        .is_some_and(|h| h.len() == 16 && h.bytes().all(|c| c.is_ascii_hexdigit()))
}
