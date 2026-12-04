use super::super::*;
use xor_xsl::shader_module::ShaderModuleOverrideValue;
/// 首片显式全屏VS/FS，不默认替换作者入口；没有VertexBuffer/Depth/Blend/MSAA。
#[derive(Debug, Clone)]
pub struct FullscreenProgramRequest {
    pub vertex_entry: String,
    pub fragment_entry: String,
    pub overrides: Vec<ShaderModuleOverrideValue>,
    pub color_format: ComputeTextureFormat,
}
/// 各pass共享resources的原slot；scissor单位为physical pixels，viewport始终全extent。
#[derive(Debug, Clone)]
pub struct FullscreenPassRequest {
    pub bindings: Vec<ComputeBinding>,
    pub target_slot: u32,
    pub scissor: Option<[u32; 4]>,
    pub clear: [f64; 4],
}
/// 请求期只借一份原资源数据；plan返回前完成原收费staging必要拷贝。
/// 每pass独立mip0 D2附件由同Target池分配，textures.mips必须为一个空数组（无CPU假上传）。
/// pass数1..64，Prepared和独立附件数量必须一致；空序列明确拒绝。
#[derive(Debug, Clone)]
pub struct FullscreenSequenceRequest<'a> {
    pub resources: ShaderResourceInputs<'a>,
    pub readback: &'a [ComputeTextureReadRange],
    pub passes: Vec<FullscreenPassRequest>,
}

impl<'a> FullscreenSequenceRequest<'a> {
    /// 旧wire的一次轻投影；资源bytes只借用，原共同plan执行必要staging拷贝。
    pub(super) fn graphics(&self) -> super::GraphicsSequenceRequest<'a> {
        use super::{GraphicsDraw, GraphicsDrawKind, GraphicsPassRequest};
        super::GraphicsSequenceRequest {
            resources: self.resources,
            readback: self.readback,
            passes: self
                .passes
                .iter()
                .map(|p| GraphicsPassRequest {
                    bindings: p.bindings.clone(),
                    target_slot: p.target_slot,
                    scissor: p.scissor,
                    clear: p.clear,
                    depth_clear: None,
                    draws: vec![GraphicsDraw {
                        vertex_buffers: Vec::new(),
                        kind: GraphicsDrawKind::Vertices {
                            first_vertex: 0,
                            vertex_count: 3,
                        },
                    }],
                })
                .collect(),
        }
    }
}
