//! 实际三角色资源、208B采样Uniform的原48B驻留头和真实诊断。
use super::{fixture as f, *};
pub(super) fn verify(renderer: &WgpuCanvasRenderer, context: &Arc<GpuContext>, label: &str) {
    let cache = renderer.scene.materials.as_ref().unwrap();
    let mut total = 0;
    let mut facts = Vec::new();
    for image in 0..3 {
        let (texture, lease) = cache.test_asset_texture_with_resource(&golden::key(image));
        let expected = golden::mips(image);
        assert_eq!(
            [texture.width(), texture.height(), texture.mip_level_count()],
            [2, 2, 2]
        );
        assert_eq!(
            texture.format(),
            if image == 0 {
                wgpu::TextureFormat::Rgba8UnormSrgb
            } else {
                wgpu::TextureFormat::Rgba8Unorm
            }
        );
        let mut bytes = 0;
        for (level, mip) in expected.iter().enumerate() {
            let raw = super::super::texture_residency::payload::read_mip(
                &texture,
                level as u32,
                [mip.width, mip.height],
                context,
            );
            super::super::image::save(&format!("{label}-image{image}-mip{level}"), "rgba", &raw);
            assert_eq!(raw.as_slice(), mip.rgba8.as_ref());
            bytes += raw.len() as u64;
        }
        assert_eq!(lease.bytes(), bytes);
        total += bytes;
        let desc = cache
            .texture_graph_layout()
            .iter()
            .find(|d| d.key == golden::key(image))
            .unwrap();
        assert_eq!(desc.logical_bytes(), Some(bytes));
        assert_eq!(desc.first_source_mip, 0);
        facts.push(serde_json::json!({"key":desc.key,"actual_extent":desc.extent,"actual_mips":desc.mip_count,
            "actual_format":desc.format,"actual_fee":lease.bytes(),"actual_lease":lease.id()}));
    }
    assert_eq!(total, 60);
    assert_eq!(cache.resident_stats().current_asset_capacity_bytes, total);
    let sampling = cache.test_sampling_owners();
    assert_eq!(sampling.len(), 1);
    assert_eq!(sampling[0].0.size(), 288);
    assert_eq!(sampling[0].1.bytes(), 288);
    assert_eq!(cache.sampling_capacity_bytes(), 288);
    let mut seen_groups: Vec<&wgpu::BindGroup> = Vec::new();
    for (bin, batch) in renderer.scene.mesh.batches.iter().enumerate() {
        let group = cache.bind_group(&batch.material_key);
        if seen_groups.contains(&group) {
            continue;
        }
        seen_groups.push(group);
        let words = super::super::texture_residency::sampling_probe::words_with_group(
            renderer,
            context,
            &format!("{label}-bin{bin}-sampling48"),
            Some(group),
        );
        let expected: [f32; 12] = [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0];
        assert_eq!(words.as_slice(), expected.map(f32::to_bits).as_slice());
    }
    material_words::verify(renderer, context, label);
    f::json(
        &format!("{label}-resources"),
        serde_json::json!({"actual_texture_facts":facts,"actual_asset_fee":total,
        "actual_sampling_fee":sampling[0].1.bytes(),"actual_sampling_lease":sampling[0].1.id(),
        "actual_diagnostics":renderer.diagnostics(),"meaning":"five slots share three role-specific textures; exact actual GPU bytes/leases, not physical VRAM or FPS"}),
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
        "独立单view只Scene640/Post64，不上传新资产"
    );
    f::json(
        label,
        serde_json::json!({"actual_diagnostics":d,"expected_existing_uniform_bytes":super::super::super::SCENE_PARAMS_SIZE + 64}),
    );
}
