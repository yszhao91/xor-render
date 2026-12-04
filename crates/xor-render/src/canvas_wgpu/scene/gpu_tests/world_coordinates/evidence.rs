//! 原始RGBA/HDR与所有AOV逐字严格比较；metadata保持各自编码时框架。
use super::*;

pub(super) fn json(label: &str, value: serde_json::Value) {
    super::super::image::save(label, "json", &serde_json::to_vec_pretty(&value).unwrap());
}
pub(super) fn facts(label: &str, renderer: &WgpuCanvasRenderer, capture: &support::Capture) {
    json(
        label,
        serde_json::json!({"scope":"显式区域原点，非自动逐view相机相对或完整f64CAD",
        "origin":renderer.world_frame().origin(),
        "maximum_local_error":renderer.world_frame().maximum_local_error(),
        "diagnostics":renderer.diagnostics(),
        "outputs":capture.frame.1.iter().map(|(m,_,_,_)|serde_json::json!({
            "view":m.view_id,"origin":m.world_frame.origin(),"frame_index":m.frame_index,
            "scene_revision":m.scene_revision,"identity_generation":m.identity_generation,
            "inverse_view_projection":m.inverse_view_projection,
            "sample_count":m.source_sample_count})).collect::<Vec<_>>(),
        "queries":capture.frame.2.iter().map(|h|serde_json::json!({"pixel":h.pixel,
            "object_id":h.object_id,"origin":h.metadata.world_frame.origin(),
            "identity_generation":h.metadata.identity_generation})).collect::<Vec<_>>() }),
    );
}
pub(super) fn equal(actual: &support::Capture, reference: &support::Capture, label: &str) {
    assert_eq!(actual.frame.0, reference.frame.0, "{label}: RGBA逐字");
    assert_eq!(actual.hdr, reference.hdr, "{label}: HDR逐字");
    assert_eq!(actual.frame.1.len(), reference.frame.1.len());
    for ((am, ad, an, ai), (bm, bd, bn, bi)) in actual.frame.1.iter().zip(&reference.frame.1) {
        assert_eq!(am.view_id, bm.view_id);
        assert_eq!(am.rect, bm.rect);
        assert_eq!(am.inverse_view_projection, bm.inverse_view_projection);
        assert_eq!(am.source_sample_count, bm.source_sample_count);
        assert_eq!(
            ad.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
            bd.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
            "{label}: depth bits"
        );
        assert_eq!(
            an.iter().map(|v| v.map(f32::to_bits)).collect::<Vec<_>>(),
            bn.iter().map(|v| v.map(f32::to_bits)).collect::<Vec<_>>(),
            "{label}: normal/roughness bits"
        );
        assert_eq!(ai, bi, "{label}: integer IDs");
        assert!(ad.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)));
        assert!(an.iter().flatten().all(|v| v.is_finite()));
        assert!(ai.iter().any(|id| *id != 0), "实际附件必须有对象");
    }
    assert_eq!(actual.frame.2.len(), reference.frame.2.len());
    for (a, b) in actual.frame.2.iter().zip(&reference.frame.2) {
        assert_eq!(a.pixel, b.pixel);
        assert_eq!(a.object_id, b.object_id, "{label}: query真实源映射");
    }
}

pub(super) fn shadows(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    label: &str,
) -> Vec<Vec<u32>> {
    let mut all = Vec::new();
    for family in renderer.scene.shadow_families.families() {
        for layer in family.layers() {
            let key = layer.key();
            all.push(super::super::cascaded_shadows::observation::depth(
                renderer,
                context,
                key,
                &format!(
                    "{label}-family{}-cascade{}",
                    key.family_slot, key.cascade_index
                ),
                false,
            ));
        }
    }
    assert!(
        all.iter().flatten().any(|bits| f32::from_bits(*bits) < 1.0),
        "实际CSM必须有非clear投影"
    );
    all
}

pub(super) fn caster_words(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    label: &str,
) -> Vec<u32> {
    let caster = renderer
        .scene
        .shadow_casters
        .as_ref()
        .expect("实际CSM caster目录");
    let (args, _, _, _) = caster.test_outputs();
    let words = super::super::visibility::read_buffer(
        context.device(),
        context.queue(),
        args,
        0,
        args.size(),
    );
    super::super::image::save(label, "u32", bytemuck::cast_slice(&words));
    assert!(words
        .as_chunks::<5>()
        .0
        .iter()
        .any(|row| row[0] > 0 && row[1] > 0));
    words
}

/// 读取真实生产ObjectRef Buffer的scope，并与同版CPU镜像核对；不是表面作者ID分配代次。
pub(super) fn gpu_scene_scope(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    label: &str,
) -> u32 {
    let crate::canvas_wgpu::scene::instance_buffers::InstanceBuffers::SceneTables(tables) =
        &renderer.scene.instance_buffers
    else {
        panic!("本生命周期合同必须使用真实Storage GPU Scene");
    };
    let buffer = tables.buffers()[2];
    let words = super::super::visibility::read_buffer(
        context.device(),
        context.queue(),
        buffer,
        0,
        buffer.size(),
    );
    super::super::image::save(label, "u32", bytemuck::cast_slice(&words));
    let scope = words[2];
    let expected = tables.test_reference(0)[2];
    json(
        label,
        serde_json::json!({"role":"真实Storage ObjectRef","stride_bytes":16,
        "scope_word":2,"gpu_scope":scope,"cpu_scope":expected,"buffer_capacity_bytes":buffer.size(),
        "scope_reset_pending":renderer.scene.instance_buffers.scope_reset_pending()}),
    );
    assert_ne!(scope, 0, "获准GPU场景scope必须非零");
    assert_eq!(scope, expected, "实际GPU引用须匹配同版CPU身份作用域");
    scope
}
