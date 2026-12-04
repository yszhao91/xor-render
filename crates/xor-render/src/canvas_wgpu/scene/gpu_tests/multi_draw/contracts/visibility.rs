//! 全在视锥内的来源集合独立oracle：检查每条20B tri/edge及实际visible写入。
use super::*;

pub(super) fn verify(
    context: &Arc<GpuContext>,
    renderer: &WgpuCanvasRenderer,
    global: bool,
    label: &str,
) {
    let visibility = renderer
        .scene
        .visibility
        .as_ref()
        .expect("实际Compute可见性资源");
    let (args_buffer, visible_buffer, bins, candidates) = visibility.test_outputs();
    let args = words(context, args_buffer, &format!("{label}-args"));
    let visible = words(context, visible_buffer, &format!("{label}-visible"));
    let mesh = &renderer.scene.mesh;
    assert_eq!(bins as usize, mesh.base_bins.len());
    assert_eq!(candidates as usize, mesh.instances.len());
    assert_eq!(
        mesh.instance_objects
            .iter()
            .filter_map(|id| id.as_deref())
            .count(),
        6
    );
    // CAD第三view保持直接来源路径；只检查实际Compute编码过的Scene/Game两个视口。
    for view in 0..2_u32 {
        for (bin, row) in mesh.base_bins.iter().enumerate() {
            let batch = &mesh.batches[row.base_batch as usize];
            let geometry = &row.geometry;
            let source: Vec<u32> = batch.instances.clone().collect();
            let first = view * candidates + batch.instances.start;
            let address = if global { first } else { 0 };
            let offset = (view as usize * bins as usize * 2 + bin) * 5;
            assert_eq!(
                &args[offset..offset + 5],
                &[
                    geometry.triangles.end - geometry.triangles.start,
                    source.len() as u32,
                    geometry.triangles.start,
                    0,
                    address,
                ],
                "{label} view{view} tri bin{bin}"
            );
            let edge = offset + bins as usize * 5;
            assert_eq!(
                &args[edge..edge + 5],
                &[
                    geometry.edges.end - geometry.edges.start,
                    source.len() as u32,
                    geometry.edges.start,
                    0,
                    address,
                ],
                "{label} view{view} edge bin{bin}"
            );
            assert_eq!(
                &visible[first as usize..first as usize + source.len()],
                source,
                "{label} view{view}实际来源集合"
            );
            if global && view == 1 {
                assert!(args[offset + 4] >= candidates && args[offset + 4] > 0);
            }
        }
    }
}
