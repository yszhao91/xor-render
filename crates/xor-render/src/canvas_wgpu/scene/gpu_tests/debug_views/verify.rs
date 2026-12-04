//! 独立f64参考查实际fragment通道与显示输出；允许16F存储的量化误差。
use super::*;
pub(super) fn rgb(bytes: &[u8], point: [usize; 2]) -> [f64; 3] {
    let offset = (point[1] * 64 + point[0]) * 8;
    std::array::from_fn(|i| {
        f64::from(
            half::f16::from_bits(u16::from_le_bytes(
                bytes[offset + i * 2..offset + i * 2 + 2]
                    .try_into()
                    .unwrap(),
            ))
            .to_f32(),
        ) * 64.
    })
}
fn srgb(value: f64) -> f64 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}
fn display(value: f64) -> u8 {
    let x = if value <= 0.0031308 {
        12.92 * value
    } else {
        1.055 * value.powf(1. / 2.4) - 0.055
    };
    (255. * x).round() as u8
}
pub(super) fn center(mode: Mode, frame: &fixture::Capture, attributes: bool) {
    let n = [
        191. / 255. * 2. - 1.,
        128. / 255. * 2. - 1.,
        238. / 255. * 2. - 1.,
    ];
    let length = n.iter().map(|x| x * x).sum::<f64>().sqrt();
    let expected = match mode {
        Mode::Depth => [(10. - 3.) / (10. - 0.1); 3],
        Mode::WorldNormal => n.map(|x| x / length * 0.5 + 0.5),
        Mode::Albedo => [0.5 * srgb(128. / 255.), 0.75 * srgb(64. / 255.), 0.25],
        Mode::Metallic => [0.8 * 153. / 255.; 3],
        Mode::Roughness => [0.6 * 51. / 255.; 3],
        Mode::IndirectAo => [1. + 0.75 * (51. / 255. - 1.); 3],
        Mode::Lit => unreachable!(),
    };
    let actual = rgb(&frame.hdr, [32, 32]);
    for (found, want) in actual.into_iter().zip(expected) {
        assert!(
            (found - want).abs() < 0.0006,
            "{mode:?} actual={actual:?} independent={expected:?}"
        );
    }
    let pixel = &frame.output[(32 * 64 + 32) * 4..(32 * 64 + 32) * 4 + 3];
    for (found, want) in pixel.iter().zip(expected.map(display)) {
        assert!(
            found.abs_diff(want) <= 1,
            "{mode:?}输出必须只用附件sRGB传递，不用ACES/曝光"
        );
    }
    let entry = if attributes { "attributes" } else { "storage" };
    super::super::image::save(&format!("e88-{entry}-{mode:?}"), "rgba16f", &frame.hdr);
}
pub(super) fn cad(actual: &fixture::Capture, reference: &fixture::Capture) {
    for row in 0..64usize {
        for (a, b) in [
            (&actual.output, &reference.output, 4),
            (&actual.hdr, &reference.hdr, 8),
        ]
        .into_iter()
        .map(|(a, b, stride)| {
            (
                &a[(row * 64 + 32) * stride..(row + 1) * 64 * stride],
                &b[(row * 64 + 32) * stride..(row + 1) * 64 * stride],
            )
        }) {
            assert_eq!(a, b, "混合CAD区域必须逐字节保留原Lit显示");
        }
    }
}
pub(super) fn tool_passthrough(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) {
    let mut source = scene.clone();
    source.objects[0].selected = true;
    let mut actual = fixture::renderer(context, &source, assets, fixture::config(Mode::Metallic));
    actual.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Move);
    let tools = fixture::draw(&mut actual, context, &source, false);
    assert!(!actual.scene.mesh.gizmo_instances.is_empty());
    assert!(
        tools.hdr.as_chunks::<8>().0.iter().any(|p| {
            let rgb: [u16; 3] = std::array::from_fn(|i| {
                u16::from_le_bytes(p[i * 2..i * 2 + 2].try_into().unwrap())
            });
            rgb[0] != rgb[1] || rgb[1] != rgb[2]
        }),
        "金属度灰度主图仍有真实有色工具覆盖"
    );
    assert!(actual
        .scene
        .mesh
        .gizmo_instances
        .iter()
        .all(|(slot, _)| actual.scene.mesh.instances[*slot as usize].interaction_flags() & 4 != 0));
    if let super::super::super::instance_buffers::InstanceBuffers::SceneTables(tables) =
        &actual.scene.instance_buffers
    {
        tables.test_interaction_invariants();
    }
    let mut update = source.objects[0].clone();
    update.position[0] = 0.1;
    let revision = actual.scene_revision();
    actual
        .apply_instance_delta(&crate::canvas_scene::CanvasInstanceDelta {
            base_revision: revision,
            revision: revision + 1,
            updates: vec![crate::canvas_scene::CanvasInstanceUpdate {
                object_id: update.id.clone(),
                position: Some(update.position),
                ..Default::default()
            }],
        })
        .unwrap();
    let tools = fixture::draw(&mut actual, context, &source, false);
    assert!(!actual.scene.mesh.gizmo_instances.is_empty());
    assert!(
        tools.hdr.as_chunks::<8>().0.iter().any(|p| {
            let rgb: [u16; 3] = std::array::from_fn(|i| {
                u16::from_le_bytes(p[i * 2..i * 2 + 2].try_into().unwrap())
            });
            rgb[0] != rgb[1] || rgb[1] != rgb[2]
        }),
        "金属度灰度主图仍有真实有色工具覆盖"
    );
    assert!(
        actual
            .scene
            .mesh
            .gizmo_instances
            .iter()
            .all(
                |(slot, _)| actual.scene.mesh.instances[*slot as usize].interaction_flags() & 4
                    != 0
            ),
        "工具稀疏TRS更新不能丢真实passthrough身份"
    );
}
