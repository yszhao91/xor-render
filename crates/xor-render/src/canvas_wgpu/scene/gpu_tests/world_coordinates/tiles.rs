//! 月球量级坐标的真实 GPU 内容切换：RGB/HDR/深度/法线/查询与显式参考场景一致。
use super::*;
use crate::canvas_tiles::{CanvasTileContent, CanvasTileOptions, CanvasTileScene};
use xor_terrain_streaming::tileset::ImportedTileset;

#[test]
#[ignore = "真实 GPU：层次瓦片 Ready 切换及失败保帧"]
fn tiled_world_gpu_keeps_coverage_during_loading_and_eviction() {
    let context = surface::fixture::context(false);
    let origin = [1_737_400.0, 0.0, 0.0];
    let (mut local, assets) = surface::fixture::scene_assets();
    let mut parent = local.objects[1].clone();
    parent.id = "tile-parent".into();
    parent.position = [0.; 3];
    parent.material.inline_surface.base_color = [1., 0.1, 0.1, 1.];
    parent.material.inline_surface.emissive_color = [1., 0., 0.];
    let mut left = parent.clone();
    left.id = "tile-left".into();
    left.position[0] = -0.5;
    left.scale[0] = 0.5;
    left.material.inline_surface.base_color = [0.1, 1., 0.1, 1.];
    left.material.inline_surface.emissive_color = [0., 1., 0.];
    let mut right = left.clone();
    right.id = "tile-right".into();
    right.position[0] = 0.5;
    local.objects = vec![parent, left, right];
    let world = support::world(&local, origin);
    let mut base = world.clone();
    base.objects.clear();
    // 由资产边界构建层次，验证实例位置、就绪索引和渲染所用类型一致。
    let sphere = serde_json::json!({"sphere":[origin[0],origin[1],origin[2],2.0]});
    let manifest = serde_json::json!({
        "asset":{"version":"1.1"},"geometricError":100,
        "root":{"boundingVolume":sphere,"geometricError":100,"refine":"REPLACE",
            "content":{"uri":"0.glb"},"children":[
            {"boundingVolume":sphere,"geometricError":0,"content":{"uri":"1.glb"}},
            {"boundingVolume":sphere,"geometricError":0,"content":{"uri":"2.glb"}}]}
    });
    let tree = ImportedTileset::from_json(&serde_json::to_vec(&manifest).unwrap())
        .unwrap()
        .hierarchy;
    assert_eq!(tree.nodes()[0].center, origin);
    let frame = CanvasWorldFrame::new(origin, 1e-6).unwrap();
    let views = support::world_requests(&support::requests(&local), origin);
    let config = support::config(SceneMsaaMode::Msaa4x, 2);
    let mut renderer = support::renderer(&context, &assets, config);
    let contents: Vec<_> = world
        .objects
        .iter()
        .enumerate()
        .map(|(tile, object)| CanvasTileContent {
            tile,
            objects: std::slice::from_ref(object),
        })
        .collect();
    let mut images = Vec::new();
    // 半加载仍保父；全就绪才换子；卸载一侧后回父；无覆盖时保留旧完整帧。
    for (step, (available, selected)) in [(2, vec![0]), (3, vec![1, 2]), (2, vec![0]), (0, vec![0])]
        .into_iter()
        .enumerate()
    {
        let update = renderer
            .set_tiled_world_scene(
                CanvasTileScene {
                    hierarchy: &tree,
                    base: &base,
                    contents: &contents[..available],
                },
                &views,
                frame,
                CanvasTileOptions::default(),
            )
            .unwrap();
        assert_eq!(update.selection.complete, available != 0);
        if available == 0 {
            assert!(!update.scene_changed);
        } else {
            assert_eq!(update.selection.selected, selected);
        }
        let label = format!("tiles-{step}");
        let actual = support::submit(
            support::encode_world(&mut renderer, &context, &views, surface::EXTENT).unwrap(),
            &context,
            &label,
        );
        let mut exact = base.clone();
        exact.objects = selected.iter().map(|i| world.objects[*i].clone()).collect();
        let mut reference = support::renderer(&context, &assets, config);
        reference.set_world_scene(&exact, frame).unwrap();
        let expected = support::submit(
            support::encode_world(&mut reference, &context, &views, surface::EXTENT).unwrap(),
            &context,
            &format!("{label}-reference"),
        );
        evidence::equal(&actual, &expected, &label);
        images.push(actual.hdr);
        evidence::json(
            &format!("{label}-selection"),
            serde_json::json!({
                "selected":update.selection.selected,"requests":update.selection.requests,
                "complete":update.selection.complete,"visited":update.selection.visited,
                "diagnostics":renderer.diagnostics(),"origin":frame.origin(),
            }),
        );
    }
    assert_ne!(images[0], images[1], "必须真的切换可见表面");
    assert_eq!(images[0], images[2]);
    assert_eq!(images[2], images[3], "无 Ready 根内容时保留上一完整帧");
    let revision = renderer.scene_revision;
    let mut invalid = world.objects[0].clone();
    invalid.mesh_asset = Some("missing-mesh".into());
    let bad = [CanvasTileContent {
        tile: 0,
        objects: std::slice::from_ref(&invalid),
    }];
    assert!(renderer
        .set_tiled_world_scene(
            CanvasTileScene {
                hierarchy: &tree,
                base: &base,
                contents: &bad,
            },
            &views,
            frame,
            Default::default()
        )
        .is_err());
    assert_eq!(renderer.scene_revision, revision, "不能退化为占位立方体");
}
