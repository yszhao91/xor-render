//! 同一正式地形+PBR atlas：控制源进入实际Main/AOV，自动退路与双线性有独立作者图参照。
pub(in crate::canvas_wgpu::scene::gpu_tests) mod fixture;
use super::*;
use crate::production::RenderAlphaMode;

#[test]
#[ignore = "真实GPU：Control有限PSO、Main/Normal/ARM、None/零/full/partial/双线性及Opaque/Mask"]
fn terrain_control_actual_main_normal_arm_and_no_control_reference() {
    let context = base::context(false);
    let cases = [
        (None, [0., 0., 1.], false),
        (Some([0, 0, 0, 0]), [0., 0., 1.], false),
        (Some([255, 0, 0, 255]), [1., 0., 0.], false),
        (Some([0, 255, 0, 255]), [0., 1., 0.], true),
        (Some([128, 0, 0, 128]), [128. / 255., 0., 127. / 255.], true),
    ];
    for (index, (control, expected, mask)) in cases.into_iter().enumerate() {
        let (actual, reference, assets) = fixture::input(control, expected, mask, false);
        run(
            &context,
            actual,
            reference,
            assets,
            &format!("terrain-control-case-{index}"),
            control.is_some(),
            false,
        );
    }
    let (actual, reference, assets) =
        fixture::input(Some([255, 0, 0, 255]), [1., 0., 0.], false, true);
    run(
        &context,
        actual,
        reference,
        assets,
        "terrain-control-bilinear",
        true,
        true,
    );
}
fn run(
    context: &Arc<xor_gpu::GpuContext>,
    actual: CanvasSceneSnapshot,
    reference: CanvasSceneSnapshot,
    assets: RenderAssetSnapshot,
    label: &str,
    controlled: bool,
    gradient: bool,
) {
    let mut renderer =
        super::super::fixture::renderer(context, 0, SceneMsaaMode::Disabled, 64, &actual, &assets);
    let observed =
        super::super::fixture::draw(&mut renderer, context, &actual, &format!("{label}-actual"));
    let expected = super::super::fixture::reference(
        context,
        &reference,
        &assets,
        SceneMsaaMode::Disabled,
        &format!("{label}-reference"),
    );
    assert_eq!(
        renderer
            .scene
            .pipelines
            .author_programs
            .test_control_family_count()
            > 0,
        controlled
    );
    assert_eq!(observed.lookup, expected.lookup);
    let mut count = 0;
    let mut roughness = std::collections::HashSet::new();
    for pixel in 0..64 * 32 {
        assert_eq!(
            observed.id(pixel),
            expected.id(pixel),
            "Control不能改变身份或Mask覆盖"
        );
        assert_eq!(
            observed.depth(pixel).to_bits(),
            expected.depth(pixel).to_bits(),
            "Control不是几何位移"
        );
        if observed.id(pixel) == 0 {
            continue;
        }
        count += 1;
        for axis in 0..3 {
            assert!(
                observed.rgba[pixel * 4 + axis].abs_diff(expected.rgba[pixel * 4 + axis]) <= 1,
                "Main同控制权重参照不一致：{label} pixel={pixel} axis={axis}"
            );
        }
        for axis in 0..4 {
            let half = |c: &capture::Capture| {
                half::f16::from_bits(u16::from_le_bytes(
                    c.raw[1][pixel * 8 + axis * 2..pixel * 8 + axis * 2 + 2]
                        .try_into()
                        .unwrap(),
                ))
                .to_f32()
            };
            assert!(
                (half(&observed) - half(&expected)).abs() <= 0.002,
                "Normal/ARM同源权重不一致：{label} pixel={pixel} axis={axis} actual={} reference={}",
                half(&observed),
                half(&expected)
            );
        }
        roughness.insert(u16::from_le_bytes(
            observed.raw[1][pixel * 8 + 6..pixel * 8 + 8]
                .try_into()
                .unwrap(),
        ));
    }
    assert!(count > 400, "必须实际画到地形，不能以空画面满足相等");
    if gradient {
        assert!(roughness.len() > 8, "2×2控制源必须真实跨像素插值");
    }
    let counter = renderer.scene.pipelines.author_programs.counter.clone();
    let before = counter.live();
    let owners = renderer.scene.pipelines.author_programs.test_owners();
    let stable =
        super::super::fixture::draw(&mut renderer, context, &actual, &format!("{label}-stable"));
    capture::equal_surface(&stable, &observed);
    assert_eq!(counter.live(), before, "稳定帧不得重编控制PSO");
    let next = renderer.scene.pipelines.author_programs.test_owners();
    assert_eq!(owners.len(), next.len());
    assert!(owners
        .iter()
        .all(|a| next.iter().any(|b| Arc::ptr_eq(a, b))));
}
