//! 主图多采样访问合同；自动resolve属于HdrForward，不虚构额外执行Pass。
use super::{CompiledProductionGraph, resources::Attachments};
use crate::{AccessMode, ResourceId, production::SceneMsaaMode};

/// 为实际主图编码声明全部写入；Bloom/Tone只消费hdr单采样解析结果。
pub(super) fn hdr_outputs(attachments: &Attachments) -> Vec<(ResourceId, AccessMode)> {
    let mut outputs = vec![
        (attachments.hdr, AccessMode::Write),
        (attachments.depth, AccessMode::Write),
    ];
    if let Some(color) = attachments.hdr_msaa {
        outputs.push((color, AccessMode::Write));
    }
    outputs
}

impl CompiledProductionGraph {
    /// 编译的实际主图附件合同；不代表设备能力、画质或产品验收已完成。
    pub fn scene_msaa_mode(&self) -> SceneMsaaMode {
        self.scene_msaa
    }

    /// HDR自动解析在HdrForward通道结束完成，没有独立Compute/Draw Pass。
    pub fn hdr_automatic_resolve(&self) -> bool {
        self.scene_msaa.sample_count() > 1
    }
}
