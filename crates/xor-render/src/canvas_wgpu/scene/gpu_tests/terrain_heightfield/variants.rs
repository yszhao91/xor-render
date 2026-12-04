//! CAD/交互/Mask精准fallback及独立fine caster，不拿camera粗层作投影源。
use super::*;
pub(super) fn precise_and_shadow(
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    views: &[RenderCanvasRequest],
) {
    let mut cad = views.to_vec();
    for v in &mut cad {
        v.profile = RenderCanvasProfile::Cad;
    }
    let mut a = f::renderer(context, scene, assets, config, false);
    let mut b = f::renderer(context, scene, assets, fixture::config(false), false);
    let ai = capture::submit(
        capture::encode(&mut a, context, &cad).unwrap(),
        context,
        "terrain-cad-fine",
    );
    let bi = capture::submit(
        capture::encode(&mut b, context, &cad).unwrap(),
        context,
        "terrain-cad-reference",
    );
    capture::equal_surface(&ai, &bi);
    assert!(!a.diagnostics().passes.contains(&ProductionPass::GpuMeshLod));
    let mut selected = scene.clone();
    selected.objects[0].selected = true;
    let mut tool = views.to_vec();
    tool[0].profile = RenderCanvasProfile::Scene3D;
    a.set_scene(&selected);
    capture::submit(
        capture::encode(&mut a, context, &tool).unwrap(),
        context,
        "terrain-selected-fine",
    );
    observation::levels(&a, context, "terrain-selected", [0; 4]);
    let mut mask = scene.clone();
    mask.objects[0].material.inline_surface.alpha_mode = crate::production::RenderAlphaMode::Mask;
    a.set_scene(&mask);
    capture::submit(
        capture::encode(&mut a, context, views).unwrap(),
        context,
        "terrain-mask-fine",
    );
    observation::levels(&a, context, "terrain-mask", [0; 4]);
    // 主图4×而公开Surface仍最近sample解析；同一GeoMip cut不借1×证据。
    let msaa = ProductionRendererConfig {
        scene_msaa: crate::production::SceneMsaaMode::Msaa4x,
        ..config
    };
    let mut am = f::renderer(context, scene, assets, msaa, false);
    let mut bm = f::renderer(
        context,
        scene,
        assets,
        ProductionRendererConfig {
            gpu_mesh_lod: false,
            ..msaa
        },
        false,
    );
    let ai = capture::submit(
        capture::encode(&mut am, context, views).unwrap(),
        context,
        "terrain-msaa4-coarse",
    );
    let bi = capture::submit(
        capture::encode(&mut bm, context, views).unwrap(),
        context,
        "terrain-msaa4-fine",
    );
    capture::equal_surface(&ai, &bi);
    assert!(ai.metadata.iter().all(|m| m.source_sample_count == 4));
    observation::levels(&am, context, "terrain-msaa4-selected", [0, 1, 2, 3]);
    let mut lit = scene.clone();
    lit.objects[0].shadow_caster_policy =
        crate::canvas_scene::CanvasShadowCasterPolicy::IgnoreCameraLayers;
    let mut sun = crate::canvas_scene::CanvasSceneLight::new(
        "terrain-sun",
        crate::canvas_scene::CanvasLightKind::Directional,
    );
    sun.direction = [-0.4, -1., -0.25];
    lit.lights.push(sun);
    let shadow = ProductionRendererConfig {
        shadow_quality: ShadowQuality::Low,
        ..config
    };
    let mut coarse = f::renderer(context, &lit, assets, shadow, false);
    let mut fine = f::renderer(
        context,
        &lit,
        assets,
        ProductionRendererConfig {
            gpu_mesh_lod: false,
            ..shadow
        },
        false,
    );
    capture::submit(
        capture::encode(&mut coarse, context, views).unwrap(),
        context,
        "terrain-shadow-coarse-main",
    );
    capture::submit(
        capture::encode(&mut fine, context, views).unwrap(),
        context,
        "terrain-shadow-fine-main",
    );
    assert!(coarse.scene.shadow_casters_active && fine.scene.shadow_casters_active);
    for (renderer, label) in [
        (&coarse, "terrain-coarse-caster"),
        (&fine, "terrain-fine-caster"),
    ] {
        verify_fine_caster(renderer, context, &assets.meshes[0], views.len(), label);
    }
    let depth = super::super::geometry_paging::shadow_probe::read_family_with_coverage;
    for slot in 0..views.len() as u32 {
        assert_eq!(
            depth(
                &coarse,
                context,
                slot,
                &format!("terrain-coarse-shadow-depth-{slot}"),
                true
            ),
            depth(
                &fine,
                context,
                slot,
                &format!("terrain-fine-shadow-depth-{slot}"),
                true
            )
        );
    }
}

/// 用作者细层逐面顺序核验GPU实读命令、实例来源和页中顶点。共享模板可以改变页内地址。
fn verify_fine_caster(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    source: &crate::production::RenderMeshAsset,
    families: usize,
    label: &str,
) {
    use crate::canvas_wgpu::scene::mesh::SceneVertex;
    let mesh = &renderer.scene.mesh;
    let (args, visible, bins, candidates) = renderer
        .scene
        .shadow_casters
        .as_ref()
        .unwrap()
        .test_outputs();
    let args = read::words(context, args, &format!("{label}-args"));
    let visible = read::words(context, visible, &format!("{label}-visible"));
    let pages = renderer.scene.geometry_pages.test_pages();
    let gpu: Vec<_> = pages
        .iter()
        .enumerate()
        .map(|(i, [vb, ib])| {
            (
                read::words(context, &vb.0, &format!("{label}-vb-{i}")),
                read::words(context, &ib.0, &format!("{label}-ib-{i}")),
            )
        })
        .collect();
    let bins = bins as usize;
    assert_eq!(bins, source.submeshes.len());
    assert_eq!(candidates as usize, bins);
    assert_eq!(args.len(), families * 2 * bins * 5);
    let stride = size_of::<SceneVertex>() / size_of::<u32>();
    for family in 0..families {
        for (bin, physical) in mesh.base_bins.iter().enumerate() {
            let patch = physical.base_batch as usize;
            let author = &source.submeshes[patch];
            let slot = (family * 2 * bins + bin) * 5;
            let draw = &args[slot..slot + 5];
            let first_instance = family as u32 * candidates + patch as u32;
            assert_eq!(draw[0], author.index_count);
            assert_eq!(draw[1], 1);
            assert_eq!(draw[4], first_instance);
            assert_eq!(visible[draw[4] as usize], patch as u32);
            assert_eq!(
                &args[slot + bins * 5..slot + bins * 5 + 5],
                &[0, 1, 0, 0, first_instance]
            );
            let (vertices, indices) = &gpu[physical.geometry.page.0 as usize];
            let fine = &source.indices
                [author.index_start as usize..(author.index_start + author.index_count) as usize];
            let actual = &indices[draw[2] as usize..(draw[2] + draw[0]) as usize];
            for (&original, &index) in fine.iter().zip(actual) {
                let vertex = usize::try_from(i64::from(index) + i64::from(draw[3] as i32)).unwrap();
                let actual = &vertices[vertex * stride..(vertex + 1) * stride];
                let position = [0, 1, 2].map(|axis| f32::from_bits(actual[axis]));
                assert_eq!(position, source.vertices[original as usize].position);
                let expected = std::slice::from_ref(&mesh.vertices[original as usize]);
                assert_eq!(
                    actual,
                    bytemuck::cast_slice::<SceneVertex, u32>(expected),
                    "{label} 光族 {family} 地形块 {patch}"
                );
            }
        }
    }
}
