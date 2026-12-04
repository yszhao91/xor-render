//! 真实COW资源及旧命令Copy/Uniform读，提交顺序保持生产合同。
use super::{
    super::{fixture as f, *},
    fresh, owners,
};

pub(super) fn verify(
    actual: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &mut CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    before_image: &f::Capture,
) {
    let old = owners::Owners::new(actual);
    let old_meta = f::words(context, &old.tables[3].0, "e51-old-meta-before");
    let old_light = f::words(context, &old.light.0, "e51-old-light-before");
    let mut held = f::encode(actual, context).unwrap();
    let metadata_read = owners::staging(context, &mut held.encoder, &old.tables[3].0);
    let light_read = owners::staging(context, &mut held.encoder, &old.light.0);
    let uniform_read = super::super::uniform_probe::encode(actual, context, &mut held.encoder);
    let prior_local_bytes = actual.scene.local_lighting.budget.used_bytes();
    let prototype = scene.objects[0].clone();
    for index in 0..9 {
        let mut object = prototype.clone();
        object.id = format!("e51-growth-object-{index}");
        object.position[0] = 30.0 + index as f32;
        scene.objects.push(object);
    }
    let lamp = scene.lights[1].clone();
    for index in 7..11 {
        let mut light = lamp.clone();
        light.id = format!("e51-growth-lamp-{index}");
        light.illumination_mask = CanvasLayerMask::NONE;
        scene.lights.push(light);
    }
    scene.lights[0].illumination_mask = CanvasLayerMask::from_bits(1 << 31);
    scene.lights[0].shadow_caster_mask = CanvasLayerMask::NONE;
    actual.set_scene(scene);
    let newer = f::encode(actual, context).unwrap();
    assert_ne!(
        &old.tables[3].0,
        actual.scene.instance_buffers.storage_buffers().unwrap()[3],
        "真实Meta COW"
    );
    assert_ne!(
        old.light.0, actual.scene.local_lighting.table.buffer,
        "真实Light64 COW"
    );
    let grown_live_bytes = actual.scene.local_lighting.budget.used_bytes();
    super::super::super::image::save("e51-old-command-live-fees", "json", &serde_json::to_vec_pretty(&serde_json::json!({"actual_before_bytes":prior_local_bytes, "actual_grown_live_bytes":grown_live_bytes, "actual_old_light_bytes":old.light.0.size(), "actual_old_lease_id":old.light.1.id(), "actual_new_light_bytes":actual.scene.local_lighting.table.capacity, "actual_new_lease_id":actual.scene.local_lighting.table.lease.id(), "submission_order":"old command then newer command"})).unwrap());
    assert!(
        grown_live_bytes >= prior_local_bytes + actual.scene.local_lighting.table.capacity,
        "旧Light Buffer仍收费"
    );
    // 同Buffer热写不是任意乱序snapshot；旧command必须先于后编码者提交。
    let old_image = held.submit(context);
    f::equal("e51-old-command-hdr", &old_image, before_image);
    let grown_image = newer.submit(context);
    let old_uniform = super::super::uniform_probe::read(context, &uniform_read, "e51-old-command");
    assert_eq!(
        &old_uniform[..4],
        &[0, 1 << 31, 0, 0],
        "旧command读取自身已编码typedUniform，未串新mask"
    );
    assert_eq!(
        owners::mapped(context, &metadata_read, "e51-old-command-meta32"),
        old_meta
    );
    assert_eq!(
        owners::mapped(context, &light_read, "e51-old-command-light64"),
        old_light
    );
    super::super::uniform_probe::verify(actual, context, scene, "e51-new-command");
    fresh(
        context,
        scene,
        assets,
        config,
        &grown_image,
        "e51-new-command-fresh",
    );
    drop(old);
    f::draw(actual, context);
    super::super::clusters::rows(actual, context, scene, "e51-growth-live");
}
