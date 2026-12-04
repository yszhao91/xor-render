//! 各renderer的目录修订历史token独立；核真实GPU参数，不能强求fresh token相等。
use super::*;

pub(super) fn verify(
    actual: &WgpuCanvasRenderer,
    reference: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) {
    let a = own(actual, context, &format!("{label}-actual"));
    let b = own(reference, context, &format!("{label}-reference"));
    assert_eq!(a.len(), b.len());
    for (left, right) in a.as_chunks::<8>().0.iter().zip(b.as_chunks::<8>().0) {
        assert_eq!(left[3], right[3], "selected level一致");
        assert_eq!(&left[6..], &right[6..], "valid/reserved一致");
        // scope和view token只归各自实际owner；下面own逐字核对其GPU真输入。
    }
}

fn own(renderer: &WgpuCanvasRenderer, context: &Arc<GpuContext>, label: &str) -> Vec<u32> {
    let lod = renderer.scene.lod.as_ref().unwrap();
    let rows = f::words(context, lod.test_history(), &format!("{label}-history"));
    let refs = f::words(
        context,
        renderer.scene.instance_buffers.storage_buffers().unwrap()[2],
        &format!("{label}-references"),
    );
    let (buffer, stride) = lod.test_history_params();
    let params = f::words(context, buffer, &format!("{label}-lod-params"));
    let mut tokens = [None; 16];
    for uniform in params.chunks_exact(usize::try_from(stride / 4).unwrap()) {
        let history = &uniform[52..56]; // 原224B ABI最后16B，与实际lod_select WGSL一致。
        if history[3] == 1 {
            let slot = usize::try_from(history[0]).unwrap();
            assert!(slot < 16);
            assert_ne!(&history[1..3], &[0, 0]);
            assert!(tokens[slot].replace([history[1], history[2]]).is_none());
        }
    }
    f::json(
        label,
        serde_json::json!({"source_count":renderer.scene.mesh.lod.sources.len(),
        "history_slot_tokens_from_actual_gpu_params":tokens,
        "method":"自己的slot/gen/scope、真实224B GPU参数token与全部level/valid/reserved；不改域身份"}),
    );
    let sources = renderer.scene.mesh.lod.sources.len();
    assert!(sources > 0 && rows.len().is_multiple_of(8));
    for (index, row) in rows.as_chunks::<8>().0.iter().enumerate() {
        if row[6] == 0 {
            assert_eq!(row, &[0; 8], "未有效历史全行零");
            continue;
        }
        let draw = index % sources;
        assert_eq!(
            &row[..3],
            &refs[draw * 4..draw * 4 + 3],
            "自己的slot/gen/scope"
        );
        assert_ne!(row[2], 0);
        assert_eq!(
            &row[4..6],
            &tokens[index / sources].expect("有效历史属于实际参数槽")
        );
        assert_eq!(&row[6..], &[1, 0]);
    }
    rows
}
