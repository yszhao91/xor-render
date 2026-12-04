use crate::canvas::{CanvasAuxiliaryOutputs, PhysicalCanvasRect};
/// 输出按需收费；SDR截图不会隐式生成深度/法线/ID附件。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
pub struct CanvasCaptureChannels {
    pub sdr: bool,
    pub linear_hdr: bool,
    pub depth: bool,
    pub normal_roughness: bool,
    pub object_id: bool,
}
impl CanvasCaptureChannels {
    pub const SDR: Self = Self {
        sdr: true,
        linear_hdr: false,
        depth: false,
        normal_roughness: false,
        object_id: false,
    };
    pub const ALL: Self = Self {
        sdr: true,
        linear_hdr: true,
        depth: true,
        normal_roughness: true,
        object_id: true,
    };
    pub fn auxiliary_outputs(self) -> CanvasAuxiliaryOutputs {
        CanvasAuxiliaryOutputs {
            depth: self.depth,
            normal_roughness: self.normal_roughness,
            object_id: self.object_id,
            motion_vectors: false,
        }
    }
    pub(super) fn selected(self) -> [bool; 5] {
        [
            self.sdr,
            self.linear_hdr,
            self.depth,
            self.normal_roughness,
            self.object_id,
        ]
    }
    pub(super) fn has_exr(self) -> bool {
        self.selected()[1..].iter().any(|v| *v)
    }
}
/// 捕获指定的单个有效视图区域；不自动分块、缩小或改变作者投影。
#[derive(Debug, Clone)]
pub struct CanvasCaptureRequest {
    pub view_id: String,
    pub rect: PhysicalCanvasRect,
    pub target_extent: [u32; 2],
    pub channels: CanvasCaptureChannels,
}
