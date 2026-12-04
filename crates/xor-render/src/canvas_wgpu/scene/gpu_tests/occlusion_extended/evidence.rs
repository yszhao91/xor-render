//! 每病例在断言之前create-new追加实际/参考/原输入字节，保留首失败现场。
use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn save(
    name: &str,
    device: &wgpu::Device,
    renderer: &WgpuCanvasRenderer,
    snapshot: &CanvasSceneSnapshot,
    views: &[OcclusionViewDesc],
    result: &capture::Capture,
    rejected: &BTreeSet<String>,
    note: &str,
) {
    let prefix = format!("e41-m1-extended-{name}");
    let mut expected_ids = fixture::source_ids(snapshot, false);
    for id in rejected {
        expected_ids.remove(id);
    }
    let expected_draw_refs: BTreeSet<_> = renderer
        .scene
        .mesh
        .instance_objects
        .iter()
        .enumerate()
        .filter_map(|(draw, id)| {
            id.as_ref()
                .filter(|id| expected_ids.contains(*id))
                .map(|_| draw as u32)
        })
        .collect();
    let expected_arg_counts = result.catalog.as_ref().map(|raw| {
        let mut counts = vec![0u32; raw[1].len() / 8];
        for source in raw[0].as_chunks::<2>().0 {
            if expected_draw_refs.contains(&source[0]) {
                if let Some(count) = counts.get_mut(source[1] as usize) {
                    *count += 1;
                }
            }
        }
        raw[1]
            .as_chunks::<8>()
            .0
            .iter()
            .map(|bin| counts[bin[7] as usize])
            .collect::<Vec<_>>()
    });
    let batches:Vec<_>=renderer.scene.mesh.batches.iter().map(|b| serde_json::json!({
        "indices":[b.indices.start,b.indices.end],"instances":[b.instances.start,b.instances.end],
        "mirrored":b.mirrored,"double_sided":b.double_sided,"alpha_mode":b.material.surface.alpha_mode,
        "always_shaded":b.always_shaded,
    })).collect();
    let slots: Vec<_> = views
        .iter()
        .map(|v| serde_json::json!({"slot":v.slot,"rect":v.rect}))
        .collect();
    let actual_pages: Vec<_> = renderer.scene.geometry_pages.test_pages().into_iter().enumerate()
        .map(|(slot, [(vertices, vertex_lease), (indices, index_lease)])| serde_json::json!({
            "slot":slot,
            "vertices":{"handle":format!("{vertices:?}"),"bytes":vertices.size(),"usage":format!("{:?}",vertices.usage()),"lease_bytes":vertex_lease.bytes()},
            "indices":{"handle":format!("{indices:?}"),"bytes":indices.size(),"usage":format!("{:?}",indices.usage()),"lease_bytes":index_lease.bytes()},
        })).collect();
    let configuration = serde_json::json!({
        "status":"UNVERIFIED_MANUAL_PRODUCER_NOT_PUBLIC_CANVAS_BRIDGE",
        "snapshot":snapshot,"views":slots,"batches":batches,
        "instance_objects":renderer.scene.mesh.instance_objects,"expected_source_ids_after_instrumentation":expected_ids,
        "instrumentation_rejected_ids":rejected,
        "expected_selected_draw_refs_unordered":expected_draw_refs,
        "expected_arg_instance_counts_per_actual_bin":expected_arg_counts,
        "selected_tail":"ignored beyond each actual instance_count; atomic output order unrestricted",
        "actual_display_style":renderer.display_style(),"actual_storage":renderer.scene.pipelines.storage_instances,
        "actual_limits":format!("{:?}",device.limits()),
        "max_compute_workgroups_per_dimension":device.limits().max_compute_workgroups_per_dimension,
        "actual_recorded_work":format!("{:?}",result.work),"note":note,
        "catalog_order":["candidates","bins","selected","args","bases","counts"],
        "table_order":["transforms","appearances","references","metadata","materials"],
        "geometry_source":"CPU全局原始拓扑；实际栅格绑定分页VB/IB，观察Buffer时配同allocation凭证",
        "actual_geometry_pages":actual_pages,
        "query_enabled":false,"min_reference_proves":"actual Reverse-Z min execution only; not query projection footprint",
    });
    super::super::image::save(
        &format!("{prefix}-configuration"),
        "json",
        &serde_json::to_vec_pretty(&configuration).unwrap(),
    );
    for (i, table) in result.tables.iter().enumerate() {
        bits(&format!("{prefix}-table{i}"), table);
    }
    bits(
        &format!("{prefix}-vertices-cpu-source"),
        &result.cpu_vertices,
    );
    bits(&format!("{prefix}-indices-cpu-source"), &result.cpu_indices);
    if let Some(catalog) = &result.catalog {
        for (i, values) in catalog.iter().enumerate() {
            bits(&format!("{prefix}-catalog{i}"), values);
        }
    }
    if let Some(reference) = &result.reference {
        bits(&format!("{prefix}-main-depth"), reference);
    }
    for view in &result.views {
        bits(&format!("{prefix}-slot{}-depth", view.slot), &view.depth);
        let expected = oracle::pyramid(view);
        for (level, (actual, reference)) in view.levels.iter().zip(&expected).enumerate() {
            bits(
                &format!("{prefix}-slot{}-mip{level}-actual", view.slot),
                actual,
            );
            bits(
                &format!("{prefix}-slot{}-mip{level}-expected", view.slot),
                reference,
            );
        }
    }
}

fn bits(name: &str, values: &[u32]) {
    super::super::image::save(
        name,
        "u32le",
        &values
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>(),
    );
}
