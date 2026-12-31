//! 实际页、五槽每mip/48B与GPU Args；没有CPU镜像替代GPU回读。
use super::{fixture as f, *};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Facts {
    selected: Option<Vec<u32>>,
    visible: Option<Vec<u32>>,
    args: Option<Vec<u32>>,
    geometry_bytes: u64,
}
pub(super) fn save(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    assets: &RenderAssetSnapshot,
    label: &str,
) -> Facts {
    let geometry_bytes = super::super::geometry_paging::observation::save(
        &format!("{label}-geometry"),
        renderer,
        context,
    );
    let mesh = &renderer.scene.mesh;
    let memory = renderer.scene.geometry_pages.memory();
    assert_eq!(memory.page_count, 1);
    // 两个实际mesh identity各4顶点/6三角索引+6生成边索引；跨对象/层只引用原页。
    let stride = std::mem::size_of::<super::super::super::mesh::SceneVertex>() as u64;
    assert_eq!(stride, 72);
    assert_eq!(memory.vertex_used_bytes, 8 * stride);
    assert_eq!(memory.index_used_bytes, 24 * 4);
    assert_eq!(memory.current_capacity_bytes, 8 * stride + 24 * 4);
    let firsts = std::array::from_fn(|slot| {
        assets.textures[slot]
            .mips
            .iter()
            .position(|mip| mip.width.max(mip.height) <= 4)
            .unwrap() as u32
    });
    super::super::texture_residency::payload::verify(
        renderer,
        context,
        assets,
        firsts,
        &format!("{label}-textures"),
    );
    let Some(lod) = &renderer.scene.lod else {
        assert!(
            !renderer.scene.pipelines.storage_instances,
            "本合同Storage请求必须有真实LOD"
        );
        return Facts {
            selected: None,
            visible: None,
            args: None,
            geometry_bytes,
        };
    };
    assert!(renderer.scene.lod_active_views[0]);
    assert!(renderer.scene.indirect_index_mode.global_first_instance());
    let read = |buffer: &wgpu::Buffer, name: &str| {
        super::super::data_layers::fixture::words(context, buffer, &format!("{label}-{name}"))
    };
    let [selected_buffer, visible_buffer, args_buffer] = lod.test_outputs();
    let selected = read(selected_buffer, "selected");
    let visible = read(visible_buffer, "visible");
    let args = read(args_buffer, "args");
    let mut expected = vec![0; mesh.instances.len()];
    // 普通静态遮罩和不透明子槽均使用作者 LOD。两对象在当前 65 px 视口
    // 的 0.001 m 局部误差经 0.4 倍缩放、4 m 视距投影后低于 0.5 px。
    let mut selected_per_mode = [0; 2];
    for batch in &mesh.batches {
        if matches!(
            batch.material.surface.alpha_mode,
            RenderAlphaMode::Opaque | RenderAlphaMode::Mask
        ) {
            for source in batch.instances.clone() {
                if mesh.instance_objects[source as usize]
                    .as_deref()
                    .is_some_and(|id| id.starts_with("fine-"))
                {
                    expected[source as usize] = 1;
                    selected_per_mode[usize::from(
                        batch.material.surface.alpha_mode == RenderAlphaMode::Mask,
                    )] += 1;
                }
            }
        }
    }
    assert_eq!(&selected[..expected.len()], &expected);
    assert_eq!(selected_per_mode, [2, 2]);
    let mut shared = Vec::new();
    for bin in mesh.lod.bins.iter().filter(|bin| bin.level == 1) {
        let base = mesh
            .base_bins
            .iter()
            .find(|base| {
                base.geometry == bin.geometry
                    && mesh.batches[base.base_batch as usize]
                        .instances
                        .clone()
                        .all(|source| {
                            mesh.instance_objects[source as usize].as_deref() == Some("coarse-a")
                        })
            })
            .expect("LOD实际页地址必须复用同coarse key/rev的显式base");
        shared.push(serde_json::json!({"lod_owner":bin.base_batch,"base_owner":base.base_batch,"actual_page":bin.geometry.page.0,
            "triangles":[bin.geometry.triangles.start,bin.geometry.triangles.end],"edges":[bin.geometry.edges.start,bin.geometry.edges.end]}));
    }
    assert_eq!(
        shared.len(),
        2,
        "两个子槽跨LOD/base复用真实页，而非另建层VB/IB"
    );
    let mut first = 0;
    for (index, bin) in mesh.lod.bins.iter().enumerate() {
        let draws: Vec<_> = bin
            .sources
            .clone()
            .filter(|&source| expected[source as usize] == bin.level)
            .collect();
        assert_eq!(
            &visible[first as usize..first as usize + draws.len()],
            draws.as_slice()
        );
        for (edges, range) in [
            (false, &bin.geometry.triangles),
            (true, &bin.geometry.edges),
        ] {
            let offset = (index + usize::from(edges) * mesh.lod.bins.len()) * 5;
            assert_eq!(
                &args[offset..offset + 5],
                &[
                    range.end - range.start,
                    draws.len() as u32,
                    range.start,
                    0,
                    first
                ],
                "actual global args bin{index} edges={edges}"
            );
        }
        first += bin.sources.end - bin.sources.start;
    }
    assert_eq!(first, lod.candidate_count());
    f::json(
        &format!("{label}-routing"),
        serde_json::json!({"source_objects":mesh.instance_objects,"selected_expected":expected,
        "shared_physical_routes":shared,"actual_geometry_capacity":memory,"actual_candidate_count":first,
        "identity_boundary":"mesh(key,revision) reuse; CPU bank alias is not arbitrary GPU allocation identity"}),
    );
    Facts {
        selected: Some(selected),
        visible: Some(visible),
        args: Some(args),
        geometry_bytes,
    }
}

pub(super) fn shadow(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) -> Vec<u32> {
    assert!(renderer
        .diagnostics()
        .passes
        .contains(&ProductionPass::ShadowMap));
    assert!(renderer
        .scene
        .mesh
        .batches
        .iter()
        .any(
            |batch| batch.material.surface.alpha_mode == RenderAlphaMode::Mask
                && batch.casts_shadow
        ));
    super::super::geometry_paging::shadow_probe::read_family_with_coverage(
        renderer, context, 0, label, true,
    )
}
