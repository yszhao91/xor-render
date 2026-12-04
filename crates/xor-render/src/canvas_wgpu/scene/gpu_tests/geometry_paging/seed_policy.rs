//! 公共种子集合与逐view深度是两层合同；期望由公开输入定义，不从actual回推。
use super::*;

#[test]
#[ignore = "真实GPU：合法selected/hovered保留公共superset，Scene/CAD清0而Game逐像素等去交互参考"]
fn public_seed_superset_retains_interaction_while_only_game_writes_depth() {
    let context = fixture::context(256 << 10);
    assert_eq!(
        fixture::views()
            .iter()
            .map(|v| v.profile)
            .collect::<Vec<_>>(),
        [
            RenderCanvasProfile::Scene3D,
            RenderCanvasProfile::Game,
            RenderCanvasProfile::Cad
        ]
    );
    for (phase, selected, hovered) in [
        ("selected", true, false),
        ("hovered", false, true),
        ("both", true, true),
    ] {
        let mut scene = data::consumers();
        scene.objects.retain(|object| object.id == "ordered-a0");
        assert_eq!(scene.objects.len(), 1);
        let object = &mut scene.objects[0];
        object.selected = selected;
        object.hovered = hovered;
        assert_eq!(
            object.material.inline_surface.alpha_mode,
            crate::production::RenderAlphaMode::Opaque
        );
        let mut neutral = scene.clone();
        neutral.objects[0].selected = false;
        neutral.objects[0].hovered = false;
        let assets = RenderAssetSnapshot::default();
        let config = fixture::config(1024, false, true);
        let mut actual = fixture::renderer(&context, &scene, &assets, config);
        let mut reference = fixture::renderer(&context, &neutral, &assets, config);
        let actual_frame = fixture::draw(&mut actual, &context);
        let reference_frame = fixture::draw(&mut reference, &context);
        let label = format!("seed-policy-{phase}");
        // 先保全真实图像/每view所有深度和mip，再执行政策断言；不选择性丢样。
        for (side, frame) in [("actual", actual_frame), ("reference", reference_frame)] {
            super::super::image::save(&format!("{label}-{side}"), "rgba", &frame.output);
            super::super::image::save(&format!("{label}-{side}"), "rgba16f", &frame.hdr);
        }
        let depths = read_views(&actual, &context, &format!("{label}-actual"));
        let baseline = read_views(&reference, &context, &format!("{label}-reference"));
        let actual_set = oracle::m1_sources(
            &context,
            &actual,
            &format!("{label}-actual"),
            &["ordered-a0"],
            1,
            36 * 3,
        );
        let reference_set = oracle::m1_sources(
            &context,
            &reference,
            &format!("{label}-reference"),
            &["ordered-a0"],
            1,
            36 * 3,
        );
        assert_eq!(
            actual_set, reference_set,
            "交互不得压缩公共set或改变物理页目录"
        );
        assert_eq!(depths.len(), 3);
        assert_eq!(baseline.len(), 3);
        for (slot, ((actual_slot, current), (reference_slot, expected))) in
            depths.iter().zip(&baseline).enumerate()
        {
            assert_eq!(*actual_slot, slot as u32);
            assert_eq!(*reference_slot, slot as u32);
            assert!(
                expected[0].iter().any(|&v| f32::from_bits(v) > 0.0),
                "参考必须真实覆盖每个view"
            );
            if slot == 1 {
                assert!(
                    current[0].iter().any(|&v| f32::from_bits(v) > 0.0),
                    "Game必须真实画入交互对象"
                );
                assert_eq!(
                    current, expected,
                    "Game完整深度/每级HZB与无交互参考逐字一致"
                );
            } else {
                assert!(
                    current.iter().flatten().all(|&v| v == 0.0_f32.to_bits()),
                    "Scene/CAD的全部depth/HZB保护合法交互对象"
                );
            }
        }
    }
}

fn read_views(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) -> Vec<(u32, Vec<Vec<u32>>)> {
    renderer
        .scene
        .occlusion
        .test_views()
        .into_iter()
        .map(|view| {
            let read = |texture: &wgpu::Texture, mip, extent| {
                super::super::occlusion_producer::readback::texture(
                    context.device(),
                    context.queue(),
                    texture,
                    mip,
                    extent,
                )
            };
            let mut textures = vec![read(&view.depth.0, 0, view.extent)];
            textures.extend(
                view.mips
                    .iter()
                    .enumerate()
                    .map(|(mip, &extent)| read(&view.hzb.0, mip as u32, extent)),
            );
            for (index, words) in textures.iter().enumerate() {
                super::super::image::save(
                    &format!("{label}-slot{}-texture{index}", view.slot),
                    "u32",
                    bytemuck::cast_slice(words),
                );
            }
            for (index, words) in textures.iter().enumerate() {
                let extent = if index == 0 {
                    view.extent
                } else {
                    view.mips[index - 1]
                };
                assert_eq!(words.len(), (extent[0] * extent[1]) as usize);
                assert!(words.iter().all(|&word| {
                    let value = f32::from_bits(word);
                    value.is_finite() && (0.0..=1.0).contains(&value)
                }));
            }
            (view.slot, textures)
        })
        .collect()
}
