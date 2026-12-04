//! 两renderer有真实独立scope；历史逐行核自己的GPU引用，不把域身份强行改成相等。
use super::{fixture as f, *};

pub(super) fn verify(
    renderer: &WgpuCanvasRenderer,
    reference: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) {
    let lod = renderer.scene.lod.as_ref().unwrap();
    let actual = f::words(context, lod.test_history(), &format!("{label}-history"));
    let fixed = f::words(
        context,
        reference.scene.lod.as_ref().unwrap().test_history(),
        &format!("{label}-fixed-history"),
    );
    let refs = f::words(
        context,
        renderer.scene.instance_buffers.storage_buffers().unwrap()[2],
        &format!("{label}-references"),
    );
    let fixed_refs = f::words(
        context,
        reference.scene.instance_buffers.storage_buffers().unwrap()[2],
        &format!("{label}-fixed-references"),
    );
    let sources = renderer.scene.mesh.lod.sources.len();
    assert_eq!(actual.len(), fixed.len());
    for (index, (a, b)) in actual
        .as_chunks::<8>()
        .0
        .iter()
        .zip(fixed.as_chunks::<8>().0)
        .enumerate()
    {
        if a[6] == 0 || b[6] == 0 {
            assert_eq!(a, b, "未持有有效history的行全部八word必须一致");
            continue;
        }
        let draw = index % sources;
        assert_eq!(
            &a[..3],
            &refs[draw * 4..draw * 4 + 3],
            "实际历史归属完整slot/gen/scope"
        );
        assert_eq!(
            &b[..3],
            &fixed_refs[draw * 4..draw * 4 + 3],
            "固定参考历史归属自身真实GPU身份"
        );
        assert_ne!(a[2], 0);
        assert_ne!(b[2], 0);
        assert_eq!(&a[..2], &b[..2]);
        assert_eq!(
            &a[3..],
            &b[3..],
            "selected level/token/valid/reserved不因Count变化"
        );
    }
}
