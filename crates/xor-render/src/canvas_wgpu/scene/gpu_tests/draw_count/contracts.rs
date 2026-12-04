//! 同Context有限dense/sparse/all-zero阶段；Count/fixed输出逐字一致且旧命令空值不残留。
use super::{fixture as f, observation as o, *};

#[test]
#[ignore = "真实GPU：Count压缩与固定MDI的线性/空间/LOD、页/Mask/镜像/Blend/CAD及完整五word相等"]
fn gpu_draw_count_preserves_physical_runs_and_visible_source_indices() {
    let context = f::context();
    let (scene, assets) = data::scene();
    for (name, lod, spatial) in [
        ("linear", false, false),
        ("spatial", false, true),
        ("lod", true, false),
    ] {
        let config = f::config(lod, spatial);
        let mut actual = f::renderer(&context, &scene, &assets, config, false);
        let mut fixed = f::renderer(&context, &scene, &assets, config, true);
        let mut owners = None;
        let mut dense = None;
        let mut active_totals = Vec::new();
        for (stage, masks) in [("dense", [3, 3]), ("sparse", [1, 2]), ("zero", [0, 0])] {
            let label = format!("e59-{name}-{stage}");
            let views = data::views(&scene, masks);
            let image = o::draw_cost(
                &mut actual,
                &context,
                &views,
                &format!("{label}-count-cost"),
            );
            let reference =
                o::draw_cost(&mut fixed, &context, &views, &format!("{label}-fixed-cost"));
            f::equal(&label, &image, &reference);
            active_totals.push(o::verify(&actual, &fixed, &context, &label));
            if stage == "dense" {
                assert!(actual.diagnostics().geometry_buffer_memory.page_count > 1);
                assert!(
                    image
                        .hdr
                        .as_chunks::<8>()
                        .0
                        .iter()
                        .any(|pixel| pixel[..6].iter().any(|v| *v != 0)),
                    "真实主图不能全空"
                );
                if lod {
                    assert!(actual.scene.lod_active_views[..2].iter().all(|v| *v));
                }
                owners = Some(o::Owners::new(&actual));
                dense = Some(image);
            } else {
                owners.as_ref().unwrap().same(&actual);
            }
        }
        if o::count(&actual).is_some() {
            assert!(active_totals[0] > active_totals[1] && active_totals[1] > 0);
            assert_eq!(active_totals[2], 0, "主图两个mask0必须得到实际全部Count0");
        }
        // Wireframe沿真实edge目录压缩；Game仍实际Shaded，CAD沿原实例有序direct。
        actual.set_display_style(CanvasDisplayStyle::Wireframe);
        fixed.set_display_style(CanvasDisplayStyle::Wireframe);
        let views = data::views(&scene, [3, 3]);
        let image = f::draw(&mut actual, &context, &views);
        let reference = f::draw(&mut fixed, &context, &views);
        f::equal(&format!("e59-{name}-wireframe"), &image, &reference);
        o::verify(&actual, &fixed, &context, &format!("e59-{name}-wireframe"));
        owners.as_ref().unwrap().same(&actual);
        f::json(
            &format!("e59-{name}-summary"),
            serde_json::json!({
            "active_commands_dense_sparse_zero":active_totals,"actual_diagnostics":actual.diagnostics(),
            "reference_diagnostics":fixed.diagnostics(),"frame_extent":f::EXTENT,
            "dense_rgba_bytes":dense.unwrap().output.len(),
            "boundaries":"CAD/Blend/Shadow非Count消费者；normal/spatial/LOD仍同source/page/五word；无FPS结论"}),
        );
    }
    no_wireframe_consumer(&context, &scene, &assets);
}

fn no_wireframe_consumer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) {
    let mut without_edges = assets.clone();
    for mesh in &mut without_edges.meshes {
        for submesh in &mut mesh.submeshes {
            submesh.edge_indices = Some(Vec::new().into());
        }
    }
    let mut renderer = f::renderer(
        context,
        scene,
        &without_edges,
        f::config(false, false),
        false,
    );
    renderer.set_display_style(CanvasDisplayStyle::Wireframe);
    let views = data::views(scene, [3, 3]);
    f::draw(&mut renderer, context, &views[..1]);
    assert!(
        o::count(&renderer).is_none(),
        "无always_shaded/无实际edges的独立Scene wireframe不创建Count"
    );
    assert_eq!(
        renderer
            .diagnostics()
            .work
            .multi_draw_indexed_indirect_count_calls,
        0
    );
    assert!(!renderer
        .diagnostics()
        .passes
        .contains(&crate::production::ProductionPass::GpuDrawCount));
    f::json(
        "e59-wireframe-no-consumer",
        serde_json::json!({"actual_diagnostics":renderer.diagnostics(),
        "count_owner":false,"edge_authoring":"Some(empty),非None自动生成","claim":"实际无Count分配/编码；非禁止主图附件"}),
    );
}
