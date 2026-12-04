//! 实际动态顶点消费者存在时保留fine，不能拿rest静态来源证明代理资格。
use super::*;
pub(super) fn dynamic_source(
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    views: &[RenderCanvasRequest],
) {
    let mut rest = assets.clone();
    rest.mesh_lods.clear();
    let mesh = &mut rest.meshes[0];
    // 同动态目录要求每基元连续独占顶点；几何仍是原来两个真实三角。
    mesh.vertices = mesh
        .indices
        .iter()
        .map(|&i| mesh.vertices[i as usize])
        .collect::<Vec<_>>()
        .into();
    mesh.indices = (0..6).collect::<Vec<_>>().into();
    let mut authored = scene.clone();
    authored.hlod_groups[0].source_proof =
        Some(capture_hlod_source_proof(&authored, &rest, "proxy").unwrap());
    let mut dynamic = rest.clone();
    dynamic.meshes[0].animation = Some(Arc::new(crate::production::RenderMeshAnimation {
        source: Arc::new(xor_asset::ModelDynamicScene {
            import_scale: 1.,
            nodes: vec![xor_asset::ModelDynamicNode {
                source_index: 0,
                parent: None,
                morph_weights: vec![],
                local: xor_asset::ModelNodeTransform::Matrix([
                    [1., 0., 0., 0.],
                    [0., 1., 0., 0.],
                    [0., 0., 1., 0.],
                    [0., 0., 0., 1.],
                ]),
            }],
            skins: vec![],
            clips: vec![],
        }),
        primitives: (0..2)
            .map(|i| crate::production::RenderPrimitiveAnimation {
                vertex_start: i * 3,
                vertex_count: 3,
                node: 0,
                skin: None,
                morph_targets: vec![],
            })
            .collect(),
    }));
    let mut actual = f::renderer(context, &authored, &dynamic, config, false);
    let image = f::draw(&mut actual, context, views);
    let expected = fixture::reference(context, &authored, &dynamic, config, views, false);
    f::equal("e92-actual-dynamic-source-fine", &image, &expected);
    assert!(actual
        .diagnostics()
        .passes
        .contains(&ProductionPass::Skinning));
    assert_eq!(actual.diagnostics().hlod.proxy_view_cut_count, 0);
    observation::sets(&actual, context, "e92-dynamic-source-fine-sets", false);
    let bounds = observation::read(
        context,
        actual.scene.instance_buffers.bounds_buffer().unwrap(),
        "e92-dynamic-source-bounds",
    );
    let refs = observation::read(
        context,
        actual.scene.instance_buffers.storage_buffers().unwrap()[2],
        "e92-dynamic-source-refs",
    );
    for (draw, id) in actual.scene.mesh.instance_objects.iter().enumerate() {
        if id.as_deref().is_some_and(|v| v.starts_with("fine-")) {
            let slot = refs[draw * 4] as usize;
            assert!(
                f32::from_bits(bounds[slot * 8 + 7]) < 0.,
                "动态未知误差不能伪装静态保守边界"
            );
        }
    }
}
