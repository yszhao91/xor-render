//! 读取真实GPU所有层与208B采样Uniform的原48B驻留头；参考不借CPU计划。
use super::{fixture as f, *};

pub(super) fn verify(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    firsts: [u32; 5],
    label: &str,
) {
    let cache = renderer.scene.materials.as_ref().unwrap();
    let mut facts = Vec::new();
    let mut total = 0;
    for (slot, first) in firsts.into_iter().enumerate() {
        let expected = golden::mip_chain(slot);
        let (texture, lease) = cache.test_asset_texture_with_resource(&golden::key(slot));
        let resident = &expected[first as usize];
        assert_eq!(
            [texture.width(), texture.height()],
            [resident.width, resident.height]
        );
        assert_eq!(
            texture.mip_level_count() as usize,
            expected.len() - first as usize
        );
        assert_eq!(
            texture.format(),
            if slot == 0 || slot == 4 {
                wgpu::TextureFormat::Rgba8UnormSrgb
            } else {
                wgpu::TextureFormat::Rgba8Unorm
            }
        );
        let mut bytes = 0;
        for (physical, mip) in expected[first as usize..].iter().enumerate() {
            let raw = super::super::texture_residency::payload::read_mip(
                &texture,
                physical as u32,
                [mip.width, mip.height],
                context,
            );
            super::super::image::save(&format!("{label}-slot{slot}-mip{physical}"), "rgba", &raw);
            assert_eq!(
                raw.as_slice(),
                mip.rgba8.as_ref(),
                "actual GPU slot{slot}/mip{physical}"
            );
            bytes += raw.len() as u64;
        }
        assert_eq!(lease.bytes(), bytes);
        total += bytes;
        let descriptor = cache
            .texture_graph_layout()
            .iter()
            .find(|d| d.key == golden::key(slot))
            .unwrap();
        assert_eq!(descriptor.logical_bytes(), Some(bytes));
        assert_eq!(descriptor.first_source_mip, first);
        assert_eq!(descriptor.derived_payload_digest, None);
        facts.push(serde_json::json!({"slot":slot,"actual_descriptor":{
            "key":descriptor.key,"source_revision":descriptor.source_revision,
            "first_source_mip":descriptor.first_source_mip,"extent":descriptor.extent,
            "mip_count":descriptor.mip_count,"format":descriptor.format,
            "derived_payload_digest":descriptor.derived_payload_digest},
            "actual_fee":lease.bytes(),"actual_lease_id":lease.id()}));
    }
    let full = firsts == [0; 5];
    assert_eq!(total, if full { 80 } else { 20 });
    assert_eq!(cache.resident_stats().current_asset_capacity_bytes, total);
    let expected_scales: [f32; 12] = if full {
        [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0]
    } else {
        [1.0, 0.5, 1.0, 0.5, 1.25, 0.25, 1.0, 0.5, 1.0, 0.5, 0.0, 0.0]
    };
    let expected_words = expected_scales.map(f32::to_bits);
    let actual_words = super::super::texture_residency::sampling_probe::words(
        renderer,
        context,
        &format!("{label}-sampling48"),
    );
    assert_eq!(actual_words.as_slice(), expected_words.as_slice());
    let sampling = cache.test_sampling_owners();
    assert_eq!(sampling.len(), 1);
    assert_eq!(sampling[0].0.size(), 288);
    assert_eq!(sampling[0].1.bytes(), 288);
    assert_eq!(cache.sampling_capacity_bytes(), 288);
    f::json(
        &format!("{label}-resources"),
        serde_json::json!({
        "actual_texture_facts":facts,"actual_asset_fee":total,
        "actual_sampling_capacity":cache.sampling_capacity_bytes(),
        "actual_sampling_lease_id":sampling[0].1.id(),
        "actual_sampling_words":actual_words,"independent_expected_words":expected_words,
        "actual_diagnostics":renderer.diagnostics(),
        "claim":"GPU bytes and original BG words; no claim of FPS or physical VRAM"}),
    );
}

pub(super) fn stable(renderer: &WgpuCanvasRenderer, label: &str) {
    let d = renderer.diagnostics();
    assert!(!d.scene_mesh_rebuilt && !d.scene_bounds_rebuilt && !d.spatial.tree_rebuilt);
    assert_eq!(
        d.uploaded_vertex_bytes
            + d.uploaded_index_bytes
            + d.uploaded_instance_bytes
            + d.uploaded_bounds_bytes
            + d.uploaded_material_parameter_bytes,
        0
    );
    assert_eq!(d.texture_residency.uploaded_sampling_uniform_bytes, 0);
    assert_eq!(d.material_bind_groups_created, 0);
    assert_eq!(d.replayed_upload_bytes, 0);
    assert_eq!(
        d.frame_upload_bytes,
        super::super::super::SCENE_PARAMS_SIZE + 64,
        "独立单view仅Scene640/Post64，没有新纹理Copy"
    );
    f::json(
        label,
        serde_json::json!({"actual_diagnostics":d,
        "expected_existing_uniform_copy_bytes":super::super::super::SCENE_PARAMS_SIZE + 64}),
    );
}

pub(super) fn reference_tail(renderer: &WgpuCanvasRenderer, context: &Arc<GpuContext>) {
    let status = renderer.material_texture_residency_status();
    assert_eq!(status.accepted, MaterialTextureResidencyPolicy::Full);
    let cache = renderer.scene.materials.as_ref().unwrap();
    for slot in 0..5 {
        let (texture, lease) = cache.test_asset_texture_with_resource(&golden::key(slot));
        assert_eq!(
            [texture.width(), texture.height(), texture.mip_level_count()],
            [1; 3]
        );
        assert_eq!(lease.bytes(), 4);
    }
    assert_eq!(cache.resident_stats().current_asset_capacity_bytes, 20);
    assert_eq!(cache.sampling_capacity_bytes(), 288);
    let words = super::super::texture_residency::sampling_probe::words(
        renderer,
        context,
        "e55-golden-tail-sampling48",
    );
    let expected: [f32; 12] = [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0];
    assert_eq!(words.as_slice(), expected.map(f32::to_bits).as_slice());
    f::json(
        "e55-golden-tail-reference",
        serde_json::json!({
        "actual_policy":status,"actual_sampling_words":words,"actual_capacity":20,
        "reference":"handwritten author mips sliced at frozen [1,1,2,1,1], revision2; normal Full upload",
        "claim":"same actual 1x1 texture descriptors; separate all1 reference48 and scaled actual48, no equality claim across words"}),
    );
}
