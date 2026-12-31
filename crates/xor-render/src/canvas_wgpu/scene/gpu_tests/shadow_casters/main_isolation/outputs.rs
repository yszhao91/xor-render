//! 检查实际主Args引用、LOD selected/history；来源不能包含隐藏对象。
use super::super::{fixture as f, *};
use crate::canvas_wgpu::scene::gpu_tests::instance_storage::metadata_offset;

pub(super) fn verify(
    r: &WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
    label: &str,
) {
    let refs = f::words(
        ctx,
        r.scene.instance_buffers.storage_buffers().unwrap()[2],
        &format!("{label}-refs"),
    );
    let meta = f::words(
        ctx,
        r.scene.instance_buffers.storage_buffers().unwrap()[3],
        &format!("{label}-metadata"),
    );
    let hidden = |draw: u32| meta[metadata_offset(&refs, draw as usize) + 6] & 1 != 0;
    assert!(r
        .scene
        .mesh
        .instance_objects
        .iter()
        .enumerate()
        .any(|(draw, id)| id.as_deref() == Some("hidden-opaque") && hidden(draw as u32)));
    if let Some(visibility) = &r.scene.visibility {
        let (args, visible, bins, _) = visibility.test_outputs();
        let args = f::words(ctx, args, &format!("{label}-main-args"));
        let visible = f::words(ctx, visible, &format!("{label}-main-visible"));
        assert!(r.scene.indirect_index_mode.global_first_instance());
        for view in 0..requests.len() {
            for bin in 0..bins as usize {
                let row = &args[(view * bins as usize * 2 + bin) * 5..][..5];
                for &draw in &visible[row[4] as usize..row[4] as usize + row[1] as usize] {
                    assert!(!hidden(draw), "主Visible不得引用MAIN_HIDDEN");
                }
            }
        }
    }
    if let Some(lod) = &r.scene.lod {
        let [selected, visible, args] = lod.test_outputs();
        let selected = f::words(ctx, selected, &format!("{label}-lod-selected"));
        let visible = f::words(ctx, visible, &format!("{label}-lod-visible"));
        let args = f::words(ctx, args, &format!("{label}-lod-args"));
        let history = f::words(ctx, lod.test_history(), &format!("{label}-lod-history"));
        let (params, stride) = lod.test_history_params();
        let params = f::words(ctx, params, &format!("{label}-lod-params"));
        let n = r.scene.mesh.lod.sources.len();
        for view in 0..requests.len() {
            if !r.scene.lod_active_views[view] {
                continue;
            }
            let slot = params[view * stride as usize / 4 + 52] as usize;
            for draw in 0..n {
                if hidden(draw as u32) {
                    assert_eq!(selected[view * n + draw], 0, "hidden源不能留粗LOD");
                    assert_eq!(
                        &history[(slot * n + draw) * 8..][..8],
                        &[0; 8],
                        "hidden源不能留选中history"
                    );
                }
            }
            for bin in 0..lod.bin_count() as usize {
                let row = &args[(view * lod.bin_count() as usize * 2 + bin) * 5..][..5];
                for &draw in &visible[row[4] as usize..row[4] as usize + row[1] as usize] {
                    assert!(!hidden(draw));
                }
            }
        }
    }
}
