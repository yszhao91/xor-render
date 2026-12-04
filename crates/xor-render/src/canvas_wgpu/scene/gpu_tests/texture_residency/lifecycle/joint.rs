//! 同帧质量与业务Delta/结构Full走真实公共入口，不以孤立texture-only冒充合批事务。
use super::super::{fixture as f, *};
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};

pub(super) fn verify(
    actual: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &mut CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) {
    let old = super::super::owners::Owners::new(actual, assets);
    scene.objects[0].material.inline_surface.roughness = 0.43;
    scene.objects[0].material.inline_surface.base_color = [0.5, 0.8, 0.6, 1.0];
    let revision = actual.scene_revision();
    actual
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision: revision,
            revision: revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: scene.objects[0].id.clone(),
                material_surface: Some(scene.objects[0].material.inline_surface.clone()),
                ..Default::default()
            }],
        })
        .unwrap();
    actual
        .set_material_texture_residency(MaterialTextureResidencyPolicy::MaxDimension(64))
        .unwrap();
    let output = f::draw(actual, context);
    old.assert_geometry_same(actual, assets);
    assert_eq!(
        actual.material_texture_residency_status().accepted,
        MaterialTextureResidencyPolicy::MaxDimension(64)
    );
    let firsts = f::firsts(assets, 64);
    super::super::payload::verify(actual, context, assets, firsts, "e52-joint-delta-tail");
    let (mut reference, views) = f::reference(
        context,
        scene,
        assets,
        config,
        firsts,
        &actual.scene.pipelines,
    );
    f::equal(
        "e52-joint-numerical-delta-fullview",
        &output,
        &f::draw(&mut reference, context),
    );
    f::save("e52-joint-numerical-delta", actual, &output);
    drop((reference, views, old));

    let mut new_object = scene.objects[0].clone();
    new_object.id = "e52-structural-addition".into();
    new_object.position = [0.4, 0.0, 0.0];
    new_object.scale = [0.35; 3];
    scene.objects.push(new_object);
    actual.set_scene(scene);
    actual
        .set_material_texture_residency(MaterialTextureResidencyPolicy::MaxDimension(129))
        .unwrap();
    let full = f::draw(actual, context);
    assert_eq!(
        actual.material_texture_residency_status().accepted,
        MaterialTextureResidencyPolicy::MaxDimension(129)
    );
    assert_eq!(
        actual.scene.mesh.instances.len(),
        2,
        "结构Full真的新增实际实例"
    );
    let firsts = f::firsts(assets, 129);
    super::super::payload::verify(actual, context, assets, firsts, "e52-joint-full-tail");
    let (mut reference, views) = f::reference(
        context,
        scene,
        assets,
        config,
        firsts,
        &actual.scene.pipelines,
    );
    f::equal(
        "e52-joint-structural-full-fullview",
        &full,
        &f::draw(&mut reference, context),
    );
    super::super::precision::observe(
        context,
        scene,
        assets,
        config,
        firsts,
        &full,
        "e52-joint-structural-full-precision",
    );
    f::save("e52-joint-structural-full", actual, &full);
    drop((reference, views));
}
