//! TAA保留lane只扩大Count筛选；作者LOD误差与语义VP不逐相位改变。
use super::*;
use crate::canvas_wgpu::scene::visibility::lod::LodViewParams;

#[test]
fn temporal_count_flag_keeps_lod_select_metric_scan_addresses_and_indirect_routes() {
    let (sources, errors, bins) = fixture();
    let plan = plan(&sources, &errors, &bins).unwrap();
    let matrix = [
        [1., 0., 0., 0.],
        [0., 2., 0., 0.],
        [0., 0., 0.01, -1.],
        [0., 0., 0.1, 0.],
    ];
    let base = LodViewParams::new(&plan, 1, matrix, [100, 70], 1.25).unwrap();
    let taa = base.with_temporal_aa(true);
    let old = bytemuck::bytes_of(&base);
    let actual = bytemuck::bytes_of(&taa);
    assert_eq!(actual.len(), 224);
    // levels[1].w位于64B矩阵+16B计数+第二行偏移12；只此4B可变。
    assert_eq!(&actual[..108], &old[..108]);
    assert_eq!(&actual[108..112], &1u32.to_le_bytes());
    assert_eq!(&actual[112..], &old[112..]);
    assert_eq!(bytemuck::bytes_of(&taa.with_temporal_aa(false)), old);
    assert_eq!(&actual[..64], bytemuck::cast_slice::<[f32; 4], u8>(&matrix));
    // scan x/y/z、source/candidate/输出地址与viewport阈值保留，由原GPU核消费。
    assert_eq!(taa.view_projection, base.view_projection);
    assert_eq!(taa.counts, base.counts);
    assert_eq!(taa.source_counts, base.source_counts);
    assert_eq!(taa.viewport, [50., 35., 1.25, 0.]);
    for (a, b) in taa.levels.iter().zip(base.levels) {
        assert_eq!(&a[..3], &b[..3]);
    }
}
