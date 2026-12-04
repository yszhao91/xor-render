//! 只回读真实Main Args/Visible；期望对象集合由独立作者输入给出。
use super::*;
pub(super) fn read(
    context: &Arc<xor_gpu::GpuContext>,
    buffer: &wgpu::Buffer,
    label: &str,
) -> Vec<u32> {
    super::super::data_layers::fixture::words(context, buffer, label)
}
pub(super) fn sets(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    label: &str,
    proxy: bool,
) {
    let (args, visible, bins) = if renderer.scene.lod_enabled {
        let [_, v, a] = renderer.scene.lod.as_ref().unwrap().test_outputs();
        (a, v, renderer.scene.mesh.lod.bins.len())
    } else {
        let (a, v, b, _) = renderer.scene.visibility.as_ref().unwrap().test_outputs();
        (a, v, b as usize)
    };
    let args = read(context, args, &format!("{label}-args"));
    let visible = read(context, visible, &format!("{label}-visible"));
    for slot in 0..2 {
        let ids = (0..bins)
            .flat_map(|bin| {
                let row = &args[(slot * bins * 2 + bin) * 5..][..5];
                visible[row[4] as usize..row[4] as usize + row[1] as usize]
                    .iter()
                    .map(|draw| {
                        renderer.scene.mesh.instance_objects[*draw as usize]
                            .as_ref()
                            .unwrap()
                            .clone()
                    })
            })
            .collect::<BTreeSet<_>>();
        let expected = if slot == 0 && proxy {
            BTreeSet::from(["proxy".to_owned(), "independent-background".to_owned()])
        } else {
            BTreeSet::from([
                "fine-left".to_owned(),
                "fine-right".to_owned(),
                "independent-background".to_owned(),
            ])
        };
        assert_eq!(ids, expected, "{label}: slot{slot}的实际间接Main集合");
    }
}
pub(super) fn seed(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    query: bool,
    label: &str,
) {
    let resources = renderer.scene.occlusion.test_catalog_buffers().unwrap();
    let data = read(
        context,
        &resources[0].0,
        &format!("e92-{label}-seed-source"),
    );
    assert!(!data.is_empty());
    for row in data.as_chunks::<2>().0 {
        let id = renderer.scene.mesh.instance_objects[row[0] as usize]
            .as_deref()
            .unwrap();
        assert_eq!(
            id, "independent-background",
            "不能把cut抑制的成员纳入M1独立seed"
        );
    }
    assert_eq!(
        renderer.diagnostics().occlusion_producer.query_enabled,
        query,
        "原M2只有单采样保守查询域；4×只生成seed/HZB，保留fine筛选回退"
    );
}
pub(super) fn caster(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    label: &str,
) -> Vec<u32> {
    assert!(renderer.scene.shadow_casters_active);
    let (args, visible, bins, _) = renderer
        .scene
        .shadow_casters
        .as_ref()
        .unwrap()
        .test_outputs();
    let a = read(context, args, &format!("{label}-args"));
    let v = read(context, visible, &format!("{label}-visible"));
    let ids = (0..bins as usize)
        .flat_map(|bin| {
            let row = &a[bin * 5..][..5];
            v[row[4] as usize..row[4] as usize + row[1] as usize]
                .iter()
                .map(|draw| {
                    renderer.scene.mesh.instance_objects[*draw as usize]
                        .as_ref()
                        .unwrap()
                        .clone()
                })
        })
        .collect::<BTreeSet<_>>();
    assert!(!ids.contains("proxy"));
    assert!(
        ids.contains("fine-left") && ids.contains("fine-right"),
        "相机代理不能抑制精确Shadow"
    );
    a
}
