//! 小目录只为真实图验证提供同域allocation；不模拟GPU输出。
use crate::{
    canvas::{
        CanvasAuxiliaryOutputs as Outputs, PhysicalCanvasRect as Rect, RenderCanvasProfile,
        RenderCanvasRequest,
    },
    production::{
        AuxiliaryGraphFormat as F, AuxiliaryGraphLayout, AuxiliaryGraphTexture, AuxiliaryGraphView,
    },
};
pub(super) fn request(id: &str, profile: RenderCanvasProfile, rect: Rect) -> RenderCanvasRequest {
    RenderCanvasRequest {
        id: id.into(),
        profile,
        rect,
        view_camera: None,
        auxiliary_outputs: Outputs::NONE,
        clear_color: [0.; 4],
    }
}
pub(super) fn matrix(m: rcmg_core::Mat4) -> [f32; 16] {
    let columns = [m.x_axis, m.y_axis, m.z_axis, m.w_axis];
    std::array::from_fn(|i| columns[i / 4].to_array()[i % 4])
}
pub(super) fn tex(id: u64, bytes: u64, format: F) -> AuxiliaryGraphTexture {
    AuxiliaryGraphTexture {
        allocation_id: id,
        logical_bytes: bytes,
        format,
    }
}
pub(super) fn auxiliary() -> AuxiliaryGraphLayout {
    AuxiliaryGraphLayout::new(
        vec![AuxiliaryGraphView {
            output_slot: 0,
            view_id: "game".into(),
            extent: [32, 16],
            rect: Rect::new(0, 0, 32, 16),
            requested: Outputs {
                depth: true,
                normal_roughness: true,
                ..Outputs::NONE
            },
            source_sample_count: 1,
            source_depth: tex(1, 512 * 4, F::Depth32Float),
            source_normal_roughness: Some(tex(2, 512 * 8, F::Rgba16Float)),
            source_object_id: None,
            source_motion_vectors: None,
            source_predicted_previous_depth: None,
            depth: Some(tex(3, 512 * 4, F::R32Float)),
            normal_roughness: Some(tex(4, 512 * 8, F::Rgba16Float)),
            object_id: None,
            motion_vectors: None,
            predicted_previous_depth: None,
        }],
        None,
    )
    .unwrap()
}
