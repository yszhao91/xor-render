//! 显式诊断输入和读回；不是原Main fragment已执行的见证。
use serde::{Deserialize, Serialize};

/// 每组必须按屏幕左上、右上、左下、右下提供同一2×2 quad。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerrainMaterialProbeQuad {
    pub screen_origin: [u32; 2],
    /// 与成功帧同一局部渲染世界域；重定位时先用该帧world_frame还原局部坐标。
    pub world_positions: [[f32; 3]; 4],
    pub uvs: [[f32; 2]; 4],
}

/// 明确对象和至多8个真实quad；入口只借成功Renderer，不解析项目或Cook。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerrainMaterialProbeRequest {
    pub object_id: String,
    pub quads: Vec<TerrainMaterialProbeQuad>,
}

/// 行序为meta、基础权重、微高度权重、ARM0/1/2、roughness、normal、三层LOD。
/// meta=[GPU selector, connected, material_slot, ARM mip数]。
/// roughness=[作者值, 原PBR回退, 实际图选择后的值, 材质roughness因子]。
/// 每层LOD=[X/Y/Z轴实际clamped LOD, Y轴实际footprint]；来自原取样函数。
#[derive(Debug, Serialize)]
pub struct TerrainMaterialProbeCapture {
    pub object_id: String,
    pub material_slot: u32,
    pub cpu_selector: f32,
    pub graph_directory_digest: [u8; 32],
    pub evidence_scope: &'static str,
    pub quads: Vec<TerrainMaterialProbeQuadCapture>,
    #[serde(skip)]
    pub(super) _capture_lease: crate::canvas_wgpu::resource_budget::ResourceLease,
}

#[derive(Debug, Serialize)]
pub struct TerrainMaterialProbeQuadCapture {
    pub screen_origin: [u32; 2],
    /// 四个实际GPU像素，各有11个独立RGBA32F诊断通道。
    pub pixels: [[[f32; 4]; 11]; 4],
}

impl TerrainMaterialProbeRequest {
    pub(super) fn validate(&self) -> Result<(), String> {
        if self.object_id.is_empty() || !(1..=8).contains(&self.quads.len()) {
            return Err("材质诊断须指定对象与1..8个2×2 quad".into());
        }
        for quad in &self.quads {
            if quad.screen_origin.iter().any(|v| v % 2 != 0)
                || quad
                    .world_positions
                    .iter()
                    .flatten()
                    .any(|v| !v.is_finite())
                || quad.uvs.iter().flatten().any(|v| !v.is_finite())
            {
                return Err("材质诊断quad须从偶数屏幕原点开始且全部输入有限".into());
            }
        }
        Ok(())
    }
}
