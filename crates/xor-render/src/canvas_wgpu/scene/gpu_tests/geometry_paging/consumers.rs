//! 所有现有光栅消费者借真正物理页；有序材质/透明/边线与M1原来源不可因拆页改变。
use super::*;

#[test]
#[ignore = "真实GPU：1KiB/128KiB同Device分页、Shadow/HDR/CAD A-B-A/Blend/边线及M1完整选择/深度/HZB"]
fn paged_shadow_cad_blend_edges_and_unique_seed_selection_match_wide_pages() {
    let context = fixture::context(256 << 10);
    let scene = data::consumers();
    let assets = RenderAssetSnapshot::default();
    let mut small = fixture::renderer(
        &context,
        &scene,
        &assets,
        fixture::config(1024, false, true),
    );
    let mut wide = fixture::renderer(
        &context,
        &scene,
        &assets,
        fixture::config(128 << 10, false, true),
    );
    for (phase, style) in [
        ("edges", CanvasDisplayStyle::ShadedEdges),
        ("wire", CanvasDisplayStyle::Wireframe),
    ] {
        small.set_display_style(style);
        wide.set_display_style(style);
        let actual = fixture::draw(&mut small, &context);
        let reference = fixture::draw(&mut wide, &context);
        let label = format!("e48-paging-consumers-{phase}");
        observation::save(&format!("{label}-small"), &small, &context);
        observation::save(&format!("{label}-wide"), &wide, &context);
        fixture::equal(&label, &actual, &reference);
        assert_eq!(small.scene.mesh.transparent.len(), 2);
        assert_eq!(
            small.scene.mesh.transparent.len(),
            wide.scene.mesh.transparent.len()
        );
        assert!(small.scene.mesh.base_bins.len() > wide.scene.mesh.base_bins.len());
        assert!(
            small.diagnostics().work.geometry_page_bind_calls
                > wide.diagnostics().work.geometry_page_bind_calls
        );
        let shadow = shadow_probe::read(&small, &context, &format!("{label}-small-shadow"));
        let shadow_reference = shadow_probe::read(&wide, &context, &format!("{label}-wide-shadow"));
        assert_eq!(shadow, shadow_reference, "真实生产阴影深度缩图");
        ordered_sources(&small);
        if style == CanvasDisplayStyle::ShadedEdges {
            oracle::visibility(&context, &small, &format!("{label}-small"));
            oracle::visibility(&context, &wide, &format!("{label}-wide"));
            let selected = oracle::m1(&context, &small, &format!("{label}-small"));
            let selected_reference = oracle::m1(&context, &wide, &format!("{label}-wide"));
            assert_eq!(
                selected, selected_reference,
                "完整GPU selected目录，不只比较CPU count"
            );
            assert!(
                small.scene.occlusion.stats().seed_bins > wide.scene.occlusion.stats().seed_bins
            );
            assert_eq!(
                depth(&small, &context, &format!("{label}-small")),
                depth(&wide, &context, &format!("{label}-wide")),
                "实际3view Depth与所有HZB mip"
            );
        } else {
            assert!(
                !small.scene.occlusion.has_render_work(),
                "Wireframe保持M1既有关闭合同"
            );
        }
    }
}

fn ordered_sources(renderer: &WgpuCanvasRenderer) {
    let mesh = &renderer.scene.mesh;
    let ids: Vec<_> = mesh
        .edge_batches
        .iter()
        .flat_map(|batch| batch.instances.clone())
        .filter_map(|draw| mesh.instance_objects[draw as usize].as_deref())
        .collect();
    assert_eq!(
        ids,
        [
            "ordered-a0",
            "ordered-b",
            "ordered-a1",
            "sphere",
            "plane",
            "blend-near",
            "blend-far"
        ],
        "有序CAD/edge输入须保留A/B/A和混合来源顺序"
    );
    let indices: Vec<_> = ["ordered-a0", "ordered-b", "ordered-a1"]
        .into_iter()
        .map(|id| {
            mesh.instance_objects
                .iter()
                .position(|actual| actual.as_deref() == Some(id))
                .unwrap()
        })
        .collect();
    let owners: Vec<_> = indices
        .iter()
        .map(|&draw| {
            mesh.batches
                .iter()
                .position(|batch| batch.instances.contains(&(draw as u32)))
                .unwrap()
        })
        .collect();
    assert_eq!(owners[0], owners[2], "真正重复A绑定");
    assert_ne!(owners[0], owners[1], "B确实有不同Mask材质绑定");
    let span = &mesh.base_fragments[owners[0]];
    assert!(span.end - span.start > 1, "A覆盖多页，不能只画首片段");
}

fn depth(renderer: &WgpuCanvasRenderer, ctx: &Arc<GpuContext>, label: &str) -> Vec<Vec<u32>> {
    let mut all = Vec::new();
    let views = renderer.scene.occlusion.test_views();
    assert_eq!(views.len(), 3);
    for view in views {
        let read = |texture: &wgpu::Texture, mip, extent| {
            super::super::occlusion_producer::readback::texture(
                ctx.device(),
                ctx.queue(),
                texture,
                mip,
                extent,
            )
        };
        let values = read(&view.depth.0, 0, view.extent);
        assert!(
            values.iter().any(|&v| f32::from_bits(v) > 0.0),
            "slot{}须真正覆盖几何",
            view.slot
        );
        super::super::image::save(
            &format!("{label}-slot{}-depth", view.slot),
            "u32",
            bytemuck::cast_slice(&values),
        );
        all.push(values);
        for (mip, extent) in view.mips.into_iter().enumerate() {
            let values = read(&view.hzb.0, mip as u32, extent);
            super::super::image::save(
                &format!("{label}-slot{}-mip{mip}", view.slot),
                "u32",
                bytemuck::cast_slice(&values),
            );
            all.push(values);
        }
    }
    all
}
