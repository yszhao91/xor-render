//! 原始Depth和全部实际mip先保存再断言；期望仅来自独立区间oracle。
use super::*;
use crate::canvas_wgpu::scene::occlusion::OcclusionTestView;

pub(super) fn json(label: &str, value: serde_json::Value) {
    super::super::image::save(label, "json", &serde_json::to_vec_pretty(&value).unwrap());
}
fn bits(label: &str, values: &[u32]) {
    super::super::image::save(label, "u32", bytemuck::cast_slice(values));
}

pub(super) fn observe(
    ctx: &Arc<GpuContext>,
    renderer: &WgpuCanvasRenderer,
    label: &str,
    empty: bool,
    save_expected: bool,
) -> Vec<Vec<Vec<u32>>> {
    let views = renderer.scene.occlusion.test_views();
    let mut observed = Vec::with_capacity(views.len());
    let mut all_pairs = Vec::with_capacity(views.len());
    for view in &views {
        let (depth, actual) = pixels(ctx, view, label);
        let expected = oracle::pyramid(&depth, &view.mips);
        if save_expected {
            for (level, words) in expected.iter().enumerate() {
                bits(
                    &format!("{label}-slot{}-mip{level}-expected", view.slot),
                    words,
                );
            }
        }
        all_pairs.push((view, depth, actual, expected));
    }
    let stats = renderer.scene.occlusion.stats();
    let catalog = renderer.scene.occlusion.test_catalog_buffers();
    let mut words = Vec::new();
    if let Some(owners) = &catalog {
        for (index, (buffer, lease)) in owners.iter().enumerate() {
            assert_eq!(buffer.size(), lease.bytes());
            let raw = super::super::visibility::read_buffer(
                ctx.device(),
                ctx.queue(),
                buffer,
                0,
                buffer.size(),
            );
            bits(&format!("{label}-catalog{index}"), &raw);
            words.push(raw);
        }
    }
    json(
        label,
        serde_json::json!({
            "adapter":format!("{:?}",ctx.adapter().get_info()),"limits":format!("{:?}",ctx.device().limits()),
            "diagnostics":renderer.diagnostics(), "m1_ledger_used":renderer.scene.occlusion.test_budget().used_bytes(),
            "views":views.iter().map(|v|serde_json::json!({"slot":v.slot,"extent":v.extent,"mips":v.mips,
            "depth_bytes":v.depth.1.bytes(),"hzb_bytes":v.hzb.1.bytes(),
            "depth_lease":v.depth.1.id(),"hzb_lease":v.hzb.1.id()})).collect::<Vec<_>>(),
            "domain":"Reverse-Z near1/far0; min conservative lower bound; FTZ toward0",
            "footprint":"floor dimensions; odd axis overlapping three-child intervals; single axis one-child",
            "query":"M2 OPEN; no occlusion rejection or performance claim"
        }),
    );
    assert_eq!(views.len(), 2);
    for (view, depth, actual, expected) in all_pairs {
        assert_eq!(actual, expected, "{}每actual mip逐字min", view.slot);
        assert!(depth
            .iter()
            .all(|b| f32::from_bits(*b).is_finite() && (0.0..=1.0).contains(&f32::from_bits(*b))));
        if empty {
            assert!(depth.iter().all(|b| *b == 0));
            assert!(actual.iter().flatten().all(|b| *b == 0));
        } else {
            // 独立作者距离3，近/远0.1/10；不调用任何Xor投影或Shader位置函数求期望。
            let expected_center = if view.slot == 0 {
                0.1 * (10.0 / 3.0 - 1.0) / (10.0 - 0.1)
            } else {
                (10.0 - 3.0) / (10.0 - 0.1)
            };
            let rect = fixture::requests()[view.slot as usize].rect;
            let center =
                ((rect.y + rect.height / 2) * view.extent[0] + rect.x + rect.width / 2) as usize;
            let actual_center = f64::from(f32::from_bits(depth[center]));
            assert!(
                (actual_center - expected_center).abs() <= f64::from(8.0 * f32::EPSILON),
                "独立相机Reverse-Z距离语义: slot{} actual={actual_center} expected={expected_center}",
                view.slot
            );
            assert!(depth.contains(&0), "视口外必须保持0背景");
        }
        observed.push(actual);
    }
    assert!(stats.recorded && !renderer.diagnostics().occlusion_producer.query_enabled);
    if empty {
        assert!(catalog.is_none());
    } else {
        assert_eq!(stats.seed_candidates, 2);
        let sources: std::collections::BTreeSet<_> = words[0][..stats.seed_candidates as usize * 2]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|row| {
                renderer.scene.mesh.instance_objects[row[0] as usize]
                    .as_deref()
                    .unwrap()
            })
            .collect();
        assert_eq!(
            sources,
            std::collections::BTreeSet::from(["back-original", "back-secondary"])
        );
    }
    observed
}

pub(super) fn pixels(
    ctx: &Arc<GpuContext>,
    view: &OcclusionTestView,
    label: &str,
) -> (Vec<u32>, Vec<Vec<u32>>) {
    let depth = readback::texture(ctx.device(), ctx.queue(), &view.depth.0, 0, view.extent);
    bits(&format!("{label}-slot{}-seed-depth", view.slot), &depth);
    let levels = view
        .mips
        .iter()
        .enumerate()
        .map(|(level, &extent)| {
            let raw =
                readback::texture(ctx.device(), ctx.queue(), &view.hzb.0, level as u32, extent);
            bits(
                &format!("{label}-slot{}-mip{level}-actual", view.slot),
                &raw,
            );
            raw
        })
        .collect();
    (depth, levels)
}

pub(super) fn save_image(label: &str, capture: &Capture) {
    super::super::image::save(label, "rgba", &capture.output);
    super::super::image::save(label, "rgba16f", &capture.hdr);
}
