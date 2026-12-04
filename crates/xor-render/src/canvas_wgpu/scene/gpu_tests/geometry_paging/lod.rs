//! 实际单mesh和聚合跨Device上限，LOD不同物理片段不扩增候选；同Device宽/小页图像对照。
use super::*;

#[test]
#[ignore = "真实GPU：实际128KiB Device、单mesh超限分页、两层LOD全局20B参数与页内/跨页MDI"]
fn actual_device_limit_paged_mesh_lod_and_page_local_multi_draw_match_wide_pages() {
    let context = fixture::context(128 << 10);
    let (scene, assets) = data::lod();
    assert!(
        assets.meshes[0].vertices.len() as u64 * 64 > context.device().limits().max_buffer_size
    );
    let mut small = fixture::renderer(
        &context,
        &scene,
        &assets,
        fixture::config(32 << 10, true, false),
    );
    let mut wide = fixture::renderer(
        &context,
        &scene,
        &assets,
        fixture::config(128 << 10, true, false),
    );
    for (phase, style) in [
        ("surface", CanvasDisplayStyle::Shaded),
        ("edges", CanvasDisplayStyle::ShadedEdges),
    ] {
        small.set_display_style(style);
        wide.set_display_style(style);
        let actual = fixture::draw(&mut small, &context);
        let reference = fixture::draw(&mut wide, &context);
        let label = format!("e48-paging-lod-{phase}");
        let total = observation::save(&format!("{label}-small"), &small, &context);
        observation::save(&format!("{label}-wide"), &wide, &context);
        assert!(total > context.device().limits().max_buffer_size);
        fixture::equal(&label, &actual, &reference);
        oracle::lod(&context, &small, &format!("{label}-small"));
        oracle::lod(&context, &wide, &format!("{label}-wide"));
        runs(&small);
        super::super::draw_count::route::verify(
            &context,
            &small,
            &[crate::production::ProductionPass::HdrForward],
        );
        assert!(small.diagnostics().work.geometry_page_bind_calls > 0);
        let fine = small
            .scene
            .mesh
            .lod
            .bins
            .iter()
            .filter(|bin| bin.base_batch == 0 && bin.level == 0)
            .count();
        let coarse = small
            .scene
            .mesh
            .lod
            .bins
            .iter()
            .filter(|bin| bin.base_batch == 0 && bin.level == 1)
            .count();
        assert!(
            fine > coarse && coarse > 0,
            "各层确实存在不同fragment数，不能只改一份地址"
        );
    }
}

fn runs(renderer: &WgpuCanvasRenderer) {
    let bins = &renderer.scene.mesh.lod.bins;
    let routes = &renderer.scene.mesh.indirect_runs.lod;
    for run in routes.surface.iter().chain(&routes.edges) {
        assert!(
            run.bins
                .clone()
                .all(|bin| bins[bin as usize].geometry.page == run.page),
            "一次MDI禁止中途切VB/IB"
        );
    }
    assert!(
        routes
            .surface
            .iter()
            .any(|run| run.bins.end - run.bins.start > 1),
        "实际存在页内多命令run"
    );
    let mut changed = false;
    for (index, pair) in bins.windows(2).enumerate() {
        if pair[0].geometry.page != pair[1].geometry.page {
            changed = true;
            assert!(routes
                .surface
                .iter()
                .all(|run| !(run.bins.start <= index as u32 && run.bins.end > index as u32 + 1)));
        }
    }
    assert!(changed, "目录确实有跨页边界");
}
