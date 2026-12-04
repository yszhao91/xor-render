//! CPU只读取实际导出的原值；2/0.5是binary16精确的幂二缩放，非生产shader复算。
use super::*;
use crate::{
    production::{OutputCaptureGraph, OutputCaptureGraphRole},
    AccessMode,
};
pub(super) fn channel(plane: usize) -> CanvasCaptureChannels {
    CanvasCaptureChannels {
        sdr: plane == 0,
        linear_hdr: plane == 1,
        depth: plane == 2,
        normal_roughness: plane == 3,
        object_id: plane == 4,
    }
}
pub(super) fn floats(data: &capture::Readback, plane: usize) -> Vec<f32> {
    data.raw[plane]
        .as_slice()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect()
}
pub(super) fn depth_scale(base: &capture::Readback, actual: &capture::Readback) -> Value {
    let old = floats(base, 1);
    let new = floats(actual, 1);
    let depth = floats(base, 2);
    assert_eq!(floats(actual, 2), depth, "Post不能修改同帧真实几何Depth");
    assert_eq!(old.len(), depth.len() * 4);
    assert_eq!(new.len(), old.len());
    let mut branches = [0usize; 2];
    let mut nonzero = [false; 2];
    for (i, z) in depth.into_iter().enumerate() {
        assert!(z.is_finite() && (0.0..=1.0).contains(&z));
        let front = z > 0.5;
        branches[usize::from(front)] += 1;
        nonzero[usize::from(front)] |= old[i * 4..i * 4 + 3].iter().any(|x| *x > 0.0);
        let scale = if front { 2.0 } else { 0.5 };
        for lane in 0..4 {
            let expected = old[i * 4 + lane] * if lane == 3 { 1.0 } else { scale };
            assert_eq!(
                new[i * 4 + lane].to_bits(),
                expected.to_bits(),
                "同帧Depth分支pixel={i} lane={lane}"
            );
        }
    }
    assert!(
        branches.into_iter().all(|n| n > 0),
        "必须实际覆盖几何与背景两种Depth分支"
    );
    assert!(
        nonzero.into_iter().all(|v| v),
        "两种Depth分支都必须观测非零真实HDR"
    );
    json!({"pixel_count":old.len()/4,"far_or_background":branches[0],"near_geometry":branches[1],"exact_f32_words":old.len()})
}
pub(super) fn equal(base: &capture::Readback, actual: &capture::Readback) {
    for i in 0..5 {
        assert_eq!(base.raw[i], actual.raw[i], "CAD/None原通道{i}应逐位相同");
    }
}
pub(super) fn equal_sdr(base: &capture::Readback, actual: &capture::Readback) {
    assert_eq!(
        base.raw[0], actual.raw[0],
        "同输入HDR的实际Bloom/Tone结果必须一致"
    );
}
pub(super) fn graph(g: &OutputCaptureGraph, renderer: &WgpuCanvasRenderer) -> Value {
    let source = renderer.scene.author_post.output_allocation();
    let pass = |kind: ProductionPass| g.graph().passes().find(|p| p.name == format!("{kind:?}"));
    let Some(output) = source else {
        assert!(pass(ProductionPass::AuthorScenePost).is_none());
        return json!({"enabled":false});
    };
    let author = pass(ProductionPass::AuthorScenePost).unwrap();
    assert_eq!(author.outputs.len(), 1);
    let target = author.outputs[0].0;
    assert_eq!(author.outputs[0].1, AccessMode::Write);
    let copied = g
        .layout()
        .copies
        .iter()
        .find(|c| c.role == OutputCaptureGraphRole::LinearHdr)
        .unwrap();
    assert_eq!(copied.source_allocation_id, output.lease().id());
    assert_eq!(
        copied.source_bytes,
        8 * u64::from(fixture::EXTENT[0]) * u64::from(fixture::EXTENT[1])
    );
    for kind in [ProductionPass::BloomExtract, ProductionPass::Tonemap] {
        if let Some(p) = pass(kind) {
            assert!(p.inputs.contains(&(target, AccessMode::Read)));
        }
    }
    let temporal = pass(ProductionPass::TemporalAa).map(|p| {
        assert!(author.inputs.contains(&(p.outputs[0].0, AccessMode::Read)));
        let capture = pass(ProductionPass::TemporalCapture).unwrap();
        assert!(capture
            .inputs
            .iter()
            .chain(&capture.outputs)
            .all(|(id, _)| *id != target));
        g.graph()
            .resources()
            .find(|r| r.id == p.outputs[0].0)
            .unwrap()
            .name
            .clone()
    });
    let work = fixture::post_work(renderer).unwrap();
    assert_eq!(work.texture_copy_commands, 1);
    assert_eq!(work.texture_copy_bytes, copied.source_bytes);
    assert_eq!(
        work.draw_calls, 1,
        "本矩阵只有一个实际Game view，不得对CAD重复draw"
    );
    json!({"enabled":true,"post_allocation_id":output.lease().id(),"copy_payload_bytes":work.texture_copy_bytes,"draw_calls":work.draw_calls,"pre_post_taa_candidate":temporal})
}
