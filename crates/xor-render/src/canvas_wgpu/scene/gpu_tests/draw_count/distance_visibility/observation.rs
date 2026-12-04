//! 检查实际source Args/原引用集合及Count五word；读取不会进入生产筛选路径。
use super::*;
use std::collections::BTreeSet;

pub(super) fn verify(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    views: &[RenderCanvasRequest],
    label: &str,
) -> [BTreeSet<u32>; 2] {
    let (args, visible, bins) = if let Some(lod) = &renderer.scene.lod {
        let [_, visible, args] = lod.test_outputs();
        (args, visible, renderer.scene.mesh.lod.bins.len())
    } else {
        let (args, visible, bins, _) = renderer.scene.visibility.as_ref().unwrap().test_outputs();
        (args, visible, bins as usize)
    };
    let args = f::words(context, args, &format!("{label}-source-args"));
    let visible = f::words(context, visible, &format!("{label}-source-visible"));
    let references = f::words(
        context,
        renderer.scene.instance_buffers.storage_buffers().unwrap()[2],
        &format!("{label}-references"),
    );
    let bounds = f::words(
        context,
        renderer.scene.instance_buffers.bounds_buffer().unwrap(),
        &format!("{label}-bounds32"),
    );
    assert!(renderer.scene.indirect_index_mode.global_first_instance());
    let result = std::array::from_fn(|slot| {
        let camera = views[slot].view_camera.unwrap();
        let expected = renderer
            .scene
            .mesh
            .instance_objects
            .iter()
            .enumerate()
            .filter_map(|(draw, id)| {
                if let Some(id) = id {
                    let author = scene.objects.iter().find(|o| &o.id == id).unwrap();
                    if !author.visible || author.layers.bits() & camera.camera.cull_mask.bits() == 0
                    {
                        return None;
                    }
                }
                let object_slot = references[draw * 4] as usize;
                fixture::inside_distance(
                    &bounds[object_slot * 8..][..8],
                    camera.camera.position,
                    camera.visibility_distance.max_distance(),
                )
                .then_some(draw as u32)
            })
            .collect::<BTreeSet<_>>();
        let active = !renderer.scene.lod_enabled || renderer.scene.lod_active_views[slot];
        if !active {
            // 关闭policy的混色Scene保留历史direct表面；不能拿未运行LOD的旧槽冒充GPU证据。
            assert!(camera.visibility_distance.is_disabled());
            return expected;
        }
        let actual = (0..bins)
            .flat_map(|bin| {
                let row = &args[(slot * bins * 2 + bin) * 5..][..5];
                visible[row[4] as usize..row[4] as usize + row[1] as usize]
                    .iter()
                    .copied()
            })
            .collect::<BTreeSet<_>>();
        assert_eq!(
            actual, expected,
            "{label} slot{slot}独立f64最近点参考，已知所有作者AABB均与视锥相交"
        );
        let unknown = expected
            .iter()
            .filter(|draw| {
                let object_slot = references[**draw as usize * 4] as usize;
                f32::from_bits(bounds[object_slot * 8 + 3]) == 0.0
            })
            .count();
        assert!(unknown > 0, "实际工具来源的未知bounds必须保守保留");
        actual
    });
    if let Some(count) = o::count(renderer) {
        let active = renderer.scene.draw_count_active_views;
        super::super::packed::verify(count, context, &args, &active, label);
        assert!(
            renderer
                .diagnostics()
                .work
                .multi_draw_indexed_indirect_count_calls
                > 0
        );
    }
    f::json(
        &format!("{label}-distance-oracle"),
        serde_json::json!({
            "source_sets":result,"distances":views.iter().map(|r|r.view_camera.unwrap().visibility_distance).collect::<Vec<_>>(),
            "diagnostics":renderer.diagnostics(),
            "gpu_verified_views":[!renderer.scene.lod_enabled || renderer.scene.lod_active_views[0], !renderer.scene.lod_enabled || renderer.scene.lod_active_views[1]],
            "bounds_source":"同帧实际GPU32B世界表；f64 clamp最近点，不复制WGSL归一化算法",
            "unknown_source":"真实工具bounds w0；非未实现的蒙皮或非法作者接受证明",
            "performance_claim":null
        }),
    );
    result
}

pub(super) fn shadow(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) -> Vec<u32> {
    let casters = renderer
        .scene
        .shadow_casters
        .as_ref()
        .expect("真实独立caster producer");
    let (args, _, _, _) = casters.test_outputs();
    let args = f::words(context, args, &format!("{label}-caster-args"));
    let owners = casters.test_resources();
    let params = f::words(context, &owners[0].0, &format!("{label}-caster-params176"));
    // 本夹具最多两族；每个真实176B行的距离四lane明确关闭。
    let stride = (context
        .device()
        .limits()
        .min_uniform_buffer_offset_alignment as usize)
        .max(256)
        / 4;
    for slot in 0..params.len() / stride {
        for level in 2..6 {
            assert_eq!(params[slot * stride + 20 + level * 4 + 3], 0);
        }
    }
    assert!(args.as_chunks::<5>().0.iter().any(|row| row[1] > 0));
    args
}
