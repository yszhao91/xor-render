//! 固定作者几何的近0/远1选择，候选段first累计包含各层原source数而非可见前缀。
use super::*;

pub(super) fn verify(
    context: &Arc<GpuContext>,
    renderer: &WgpuCanvasRenderer,
    global: bool,
    label: &str,
) {
    let lod = renderer.scene.lod.as_ref().expect("真正LOD Compute目录");
    let [selected_buffer, visible_buffer, args_buffer] = lod.test_outputs();
    let selected = words(context, selected_buffer, &format!("{label}-selected"));
    let visible = words(context, visible_buffer, &format!("{label}-visible"));
    let args = words(context, args_buffer, &format!("{label}-args"));
    let mesh = &renderer.scene.mesh;
    let bins = &mesh.lod.bins;
    let mut owner = None;
    let candidates: u32 = bins
        .iter()
        .map(|bin| {
            let next = (bin.base_batch, bin.level);
            let count = if owner == Some(next) {
                0
            } else {
                bin.sources.end - bin.sources.start
            };
            owner = Some(next);
            count
        })
        .sum();
    assert_eq!(lod.candidate_count(), candidates);
    assert_eq!(lod.bin_count() as usize, bins.len());
    assert_eq!(
        mesh.instance_objects
            .iter()
            .map(|id| id.as_deref().unwrap())
            .collect::<Vec<_>>(),
        ["near", "far"]
    );
    assert_eq!(mesh.lod.sources.len(), 2);
    assert_eq!(bins.iter().map(|bin| bin.level).collect::<Vec<_>>(), [0, 1]);
    margins();
    for view in 0..2_usize {
        assert!(
            renderer.scene.lod_active_views[view],
            "{label} LOD本帧必须由主图消费"
        );
        assert_eq!(&selected[view * 2..view * 2 + 2], &[0, 1]);
        let mut first = 0_u32;
        let mut end = 0_u32;
        let mut owner = None;
        for (index, bin) in bins.iter().enumerate() {
            if owner != Some((bin.base_batch, bin.level)) {
                first = end;
                end = first + bin.sources.end - bin.sources.start;
                owner = Some((bin.base_batch, bin.level));
            }
            // 近/远来源等级来自作者输入的独立投影界，不借GPU selected重建expected。
            let source: Vec<u32> = bin
                .sources
                .clone()
                .filter(|draw| [0, 1][*draw as usize] == bin.level)
                .collect();
            let base = view as u32 * candidates + first;
            let address = if global { base } else { 0 };
            let offset = (view * bins.len() * 2 + index) * 5;
            assert_eq!(
                &args[offset..offset + 5],
                &[
                    bin.geometry.triangles.end - bin.geometry.triangles.start,
                    source.len() as u32,
                    bin.geometry.triangles.start,
                    0,
                    address,
                ],
                "{label} view{view} level{} tri",
                bin.level
            );
            let edge = offset + bins.len() * 5;
            assert_eq!(
                &args[edge..edge + 5],
                &[
                    bin.geometry.edges.end - bin.geometry.edges.start,
                    source.len() as u32,
                    bin.geometry.edges.start,
                    0,
                    address,
                ],
                "{label} view{view} level{} edge",
                bin.level
            );
            assert_eq!(
                &visible[base as usize..base as usize + source.len()],
                source
            );
            if global && view == 1 {
                assert!(args[offset + 4] >= candidates && args[offset + 4] > 0);
            }
        }
        assert_eq!(end, candidates);
    }
    assert!(
        !renderer.scene.lod_active_views[2],
        "CAD不得被LOD主图改写来源"
    );
}

fn margins() {
    let f = 1.0 / (std::f64::consts::PI / 6.0).tan();
    let error = 0.125 * 0.4;
    let bound = |height: f64, distance: f64, x: f64| {
        height * 0.5 * f * error * (distance + x + 0.4) / (distance * distance)
    };
    assert!(65.0 * 0.5 * f * error / 3.0 > 0.8);
    assert!(bound(65.0, 20.0, 3.0) < 0.2);
    // 小view近物体处于.4进入门和.5硬门之间，冷启动和稳态都保留base0。
    assert!(bound(23.0, 3.0, 0.3) > 0.4 && bound(23.0, 3.0, 0.3) < 0.5);
}
