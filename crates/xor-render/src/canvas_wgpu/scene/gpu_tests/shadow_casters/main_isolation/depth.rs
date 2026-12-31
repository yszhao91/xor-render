//! 原M1实际Depth与所有HZB mip；保持票据的真实Texture观测。
use super::super::{fixture as f, *};
use crate::canvas_wgpu::scene::gpu_tests::instance_storage::metadata_offset;
pub(super) fn read(r: &WgpuCanvasRenderer, ctx: &Arc<GpuContext>, label: &str) -> Vec<Vec<u32>> {
    let views = r.scene.occlusion.test_views();
    assert_eq!(views.len(), 2);
    let mut all = Vec::new();
    for view in views {
        let mut textures = vec![(&view.depth.0, 0, view.extent)];
        textures.extend(
            view.mips
                .iter()
                .enumerate()
                .map(|(mip, &extent)| (&view.hzb.0, mip as u32, extent)),
        );
        for (index, (texture, mip, extent)) in textures.into_iter().enumerate() {
            let words = super::super::super::occlusion_producer::readback::texture(
                ctx.device(),
                ctx.queue(),
                texture,
                mip,
                extent,
            );
            assert!(words.iter().all(|&w| f32::from_bits(w).is_finite()));
            if index == 0 {
                assert!(words.iter().any(|&w| {
                    let value = f32::from_bits(w);
                    value > 0.0 && value <= 1.0
                }));
            }
            super::super::super::image::save(
                &format!("{label}-view{}-depth{index}-mip{mip}", view.slot),
                "u32",
                bytemuck::cast_slice(&words),
            );
            all.push(words);
        }
    }
    let owners = r.scene.occlusion.test_catalog_buffers().unwrap();
    let bins = f::words(ctx, &owners[1].0, &format!("{label}-seed-bins"));
    let args = f::words(ctx, &owners[3].0, &format!("{label}-seed-args"));
    let selected = f::words(ctx, &owners[2].0, &format!("{label}-seed-selected"));
    let refs = f::words(
        ctx,
        r.scene.instance_buffers.storage_buffers().unwrap()[2],
        &format!("{label}-seed-refs"),
    );
    let meta = f::words(
        ctx,
        r.scene.instance_buffers.storage_buffers().unwrap()[3],
        &format!("{label}-seed-meta"),
    );
    for (bin, arg) in bins.as_chunks::<8>().0.iter().zip(args.as_chunks::<5>().0) {
        for &draw in &selected[bin[4] as usize..bin[4] as usize + arg[1] as usize] {
            assert_eq!(
                meta[metadata_offset(&refs, draw as usize) + 6] & 1,
                0,
                "公共Opaque seed不能保留MAIN_HIDDEN"
            );
        }
    }
    f::json(
        &format!("{label}-seed-owner"),
        serde_json::json!({"buffers":owners.iter().map(|(b,l)|serde_json::json!({"bytes":b.size(),"lease":l.id()})).collect::<Vec<_>>()}),
    );
    all
}
