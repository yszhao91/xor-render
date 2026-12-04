//! 借真实texture+原票据读取每个视图的深度与全部HZB mip，不用CPU模型代替。
use super::super::*;

pub(super) fn compare(
    shared: &WgpuCanvasRenderer,
    single: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    slot: usize,
) {
    let actual = shared.scene.occlusion.test_views();
    let reference = single.scene.occlusion.test_views();
    assert_eq!(actual.len(), 4);
    assert_eq!(reference.len(), 1);
    let a = actual
        .iter()
        .find(|view| view.slot as usize == slot)
        .unwrap();
    let r = &reference[0];
    assert_eq!(a.extent, r.extent);
    assert_eq!(a.mips, r.mips);
    let mut pairs = vec![(&a.depth.0, &r.depth.0, 0, a.extent)];
    pairs.extend(
        a.mips
            .iter()
            .enumerate()
            .map(|(mip, &extent)| (&a.hzb.0, &r.hzb.0, mip as u32, extent)),
    );
    for (index, (a, r, mip, extent)) in pairs.into_iter().enumerate() {
        let actual = super::super::super::occlusion_producer::readback::texture(
            context.device(),
            context.queue(),
            a,
            mip,
            extent,
        );
        let reference = super::super::super::occlusion_producer::readback::texture(
            context.device(),
            context.queue(),
            r,
            mip,
            extent,
        );
        let label = format!("e50-m1-view{slot}-texture{index}-mip{mip}");
        super::super::super::image::save(
            &format!("{label}-actual"),
            "u32le",
            bytemuck::cast_slice(&actual),
        );
        super::super::super::image::save(
            &format!("{label}-reference"),
            "u32le",
            bytemuck::cast_slice(&reference),
        );
        assert_eq!(actual, reference, "独立相机实际M1/HZB");
        if slot == 3 {
            assert!(actual.iter().all(|&word| word == 0.0_f32.to_bits()));
        } else if index == 0 {
            assert!(actual.iter().any(|&word| {
                let value = f32::from_bits(word);
                value > 0.0 && value <= 1.0
            }));
        }
    }
}
