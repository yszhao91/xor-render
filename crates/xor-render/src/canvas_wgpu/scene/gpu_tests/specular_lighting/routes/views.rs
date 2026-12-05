//! 混scalar同批、独立裁剪view与原LOD实际层读取。
use super::super::*;
pub(super) fn mixed(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (scene, assets) = data::data(payload);
    let request = data::request();
    let mut reference = data::renderer(
        context,
        &scene,
        &assets,
        data::config(
            SpecularAaMode::GeometricAndTexture,
            true,
            SceneMsaaMode::Disabled,
        ),
    );
    let original = capture::draw(
        &mut reference,
        context,
        std::slice::from_ref(&request),
        "e77-mixed-original",
    );
    let mut mixed = scene.clone();
    let mut behind = mixed.objects[0].clone();
    behind.id = "specular-different-scalar-behind".into();
    behind.position[2] = -0.2;
    behind.material.inline_surface.ior = Some(2.42);
    behind
        .material
        .inline_surface
        .specular
        .as_mut()
        .unwrap()
        .color = [3., 0.2, 0.7];
    mixed.objects.insert(0, behind);
    reference.set_scene(&mixed);
    let actual = capture::draw(&mut reference, context, &[request], "e77-mixed-storage");
    capture::equal(&actual, &original);
    assert_eq!(reference.scene.mesh.batches.len(), 2);
    assert!(reference
        .scene
        .mesh
        .batches
        .iter()
        .all(|b| b.instances.end - b.instances.start == 2));
}
pub(super) fn multiview(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (scene, assets) = data::data(payload);
    let mut left = data::request();
    left.rect = PhysicalCanvasRect::new(0, 0, 24, 48);
    let mut right = left.clone();
    right.id = "specular-independent-clipped".into();
    right.profile = RenderCanvasProfile::Scene3D;
    right.rect = PhysicalCanvasRect::new(24, 0, 80, 48);
    let requests = [left, right];
    let mut a = data::renderer(
        context,
        &scene,
        &assets,
        data::config(
            SpecularAaMode::GeometricAndTexture,
            false,
            SceneMsaaMode::Msaa4x,
        ),
    );
    let expected = capture::draw(&mut a, context, &requests, "e77-clipped-direct");
    let mut b = data::renderer(
        context,
        &scene,
        &assets,
        data::config(
            SpecularAaMode::GeometricAndTexture,
            true,
            SceneMsaaMode::Msaa4x,
        ),
    );
    let actual = capture::draw(&mut b, context, &requests, "e77-clipped-count");
    capture::equal(&actual, &expected);
    assert_eq!(b.diagnostics().shared_surface.produced_view_count, 2);
}
pub(super) fn lod(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (scene, mut assets) = data::data(payload);
    let mut coarse = assets.meshes[0].clone();
    coarse.key = "specular-coarse".into();
    let key = assets.meshes[0].key.clone();
    let revision = assets.meshes[0].revision;
    assets.meshes.push(coarse);
    assets
        .mesh_lods
        .push(crate::production::RenderMeshLodChain {
            base_mesh_key: key,
            base_revision: revision,
            revision: 1,
            levels: vec![crate::production::RenderMeshLodLevel {
                mesh_key: "specular-coarse".into(),
                revision,
                geometric_error_local: 0.,
            }],
        });
    let request = data::request();
    let mut baseline = data::renderer(
        context,
        &scene,
        &assets,
        data::config(
            SpecularAaMode::GeometricAndTexture,
            false,
            SceneMsaaMode::Disabled,
        ),
    );
    let expected = capture::draw(
        &mut baseline,
        context,
        std::slice::from_ref(&request),
        "e77-base-before-lod",
    );
    let mut config = data::config(
        SpecularAaMode::GeometricAndTexture,
        true,
        SceneMsaaMode::Disabled,
    );
    config.gpu_mesh_lod = true;
    let mut renderer = data::renderer(context, &scene, &assets, config);
    let actual = capture::draw(
        &mut renderer,
        context,
        &[request],
        "e77-actual-lod-specular",
    );
    capture::equal(&actual, &expected);
    assert!(renderer
        .scene
        .graph
        .passes()
        .contains(&ProductionPass::GpuMeshLod));
    assert!(renderer.scene.lod_active_views[0]);
    let (buffer, _, count) = renderer.scene.lod.as_ref().unwrap().temporal_selected();
    let levels = super::super::super::visibility::read_buffer(
        context.device(),
        context.queue(),
        buffer,
        0,
        u64::from(count) * 4,
    );
    assert!(
        levels.iter().all(|&level| level == 1),
        "真实选择声明error0的相同粗层，不能只创建LOD程序"
    );
}
