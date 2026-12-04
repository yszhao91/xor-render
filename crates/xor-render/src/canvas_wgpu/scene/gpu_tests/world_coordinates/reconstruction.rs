//! 真实ID命中与同帧GPU深度，经公开接口重建世界位置；手写正交平面数学独立参照。
use super::*;

pub(super) fn observe(
    label: &str,
    capture: &support::Capture,
    source: &CanvasWorldSceneSnapshot,
    requests: &[RenderCanvasRequest<f64>],
    frame: CanvasWorldFrame,
) {
    // 第一视图沿-Z看未旋转的XY平面；第二视图有倾斜，不套用这条独立闭式参照。
    let request = &requests[0];
    let camera = request.view_camera.unwrap().camera;
    let target = camera.target.unwrap();
    assert_eq!(camera.position[..2], target[..2]);
    assert!(camera.position[2] > target[2]);
    assert_eq!(camera.up, Some([0.0, 1.0, 0.0]));
    let crate::canvas_scene::CanvasProjection::Orthographic {
        vertical_size,
        near,
        far,
    } = camera.projection
    else {
        panic!("独立重建参照仅消费本夹具的正交相机");
    };
    let (metadata, depth, _, _) = capture
        .frame
        .1
        .iter()
        .find(|(metadata, _, _, _)| metadata.view_id == request.id)
        .unwrap();
    let mut rows = Vec::new();
    let mut all_within_bound = true;
    for hit in capture
        .frame
        .2
        .iter()
        .filter(|hit| hit.metadata.view_id == request.id)
    {
        let Some(id) = hit.object_id.as_deref() else {
            continue;
        };
        let object = source
            .objects
            .iter()
            .find(|object| object.id == id)
            .unwrap();
        assert_eq!(object.rotation_degrees, [0.0; 3]);
        assert_eq!(hit.metadata.world_frame, frame);
        assert_eq!(
            hit.metadata.inverse_view_projection,
            metadata.inverse_view_projection
        );
        let index = (hit.pixel[1] * metadata.target_extent[0] + hit.pixel[0]) as usize;
        let measured = hit
            .metadata
            .reconstruct_world_position(hit.pixel, depth[index])
            .unwrap();
        let half_height = f64::from(vertical_size) * 0.5;
        let half_width =
            half_height * f64::from(request.rect.width) / f64::from(request.rect.height);
        let normalized_x =
            (f64::from(hit.pixel[0] - request.rect.x) + 0.5) / f64::from(request.rect.width) * 2.0
                - 1.0;
        let normalized_y = 1.0
            - (f64::from(hit.pixel[1] - request.rect.y) + 0.5) / f64::from(request.rect.height)
                * 2.0;
        let expected = [
            camera.position[0] + normalized_x * half_width,
            camera.position[1] + normalized_y * half_height,
            object.position[2],
        ];
        // f32 VP/深度反投影有额外数值误差；这不是源localize的1e-6预算承诺。
        // 取8u覆盖正交投影/深度量化/逆VP乘加，f64世界加法另计16u；XY随显微视口收紧。
        let origin = frame.origin();
        let bound: [f64; 3] = std::array::from_fn(|axis| {
            let span = match axis {
                0 => half_width,
                1 => half_height,
                _ => f64::from(near) + f64::from(far) + (object.position[2] - origin[2]).abs(),
            };
            8.0 * f64::from(f32::EPSILON) * ((camera.position[axis] - origin[axis]).abs() + span)
                + 16.0 * f64::EPSILON * expected[axis].abs()
        });
        let errors: [f64; 3] = std::array::from_fn(|axis| (measured[axis] - expected[axis]).abs());
        let within_bound = (0..3).all(|axis| errors[axis] <= bound[axis]);
        all_within_bound &= within_bound;
        rows.push(serde_json::json!({"pixel":hit.pixel,"object_id":id,"depth":depth[index],
            "origin":origin,"expected_world_position":expected,"reconstructed_world_position":measured,
            "absolute_error":errors,"orthographic_float_error_bound":bound,
            "within_bound":within_bound}));
    }
    evidence::json(
        label,
        serde_json::json!({"method":"实际ID查询+复制深度→公开重建API，独立作者正交XY平面闭式参照",
        "points":rows,"scope":"像素中心，MSAA不恢复未知子样本位置；非源预算扩张"}),
    );
    assert!(!rows.is_empty(), "必须有真实非背景ID命中才能验证位置");
    assert!(all_within_bound, "{label}: f64世界位置必须符合作者平面");
}
