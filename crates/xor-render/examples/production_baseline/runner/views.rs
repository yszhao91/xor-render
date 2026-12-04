//! 同一renderer与编码器中的真实不重叠视口，保留原单view默认身份。
use crate::arguments::Arguments;
use xor_render::canvas::{PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest};

pub(super) fn requests(args: &Arguments) -> Vec<RenderCanvasRequest> {
    let [width, height] = args.extent();
    (0..args.views)
        .map(|slot| {
            // 奇数宽度将余数留给右侧，完整覆盖宿主且没有重叠或裁剪空view。
            let left = width * slot / args.views;
            let right = width * (slot + 1) / args.views;
            RenderCanvasRequest {
                auxiliary_outputs: Default::default(),
                view_camera: None,
                id: if args.views == 1 {
                    "baseline".into()
                } else {
                    format!("baseline-{slot}")
                },
                rect: PhysicalCanvasRect::new(left, 0, right - left, height),
                profile: RenderCanvasProfile::Scene3D,
                clear_color: [0.0, 0.0, 0.0, 1.0],
            }
        })
        .collect()
}
