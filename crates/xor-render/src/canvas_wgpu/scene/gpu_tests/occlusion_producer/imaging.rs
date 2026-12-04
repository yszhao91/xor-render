//! 主图真实depth一致性+每个实际HZB texel的独立NPOT min检查，绝不启用查询。
use super::*;
use crate::canvas_wgpu::uploads::FrameUploadPool;

#[test]
#[ignore = "真实GPU：M1全Opaque原始几何depth与主图一致、NPOT/单轴每mip完整min读回"]
fn current_geometry_depth_and_every_npot_hzb_texel_match_actual_depth() {
    let (device, queue) = device(false);
    assert!(
        OcclusionCapabilities::new(&device.limits(), device.features())
            .unsupported_reason
            .is_none()
    );
    for extent in [[64, 64], [17, 11], [7, 5], [1, 17], [17, 1], [1, 1]] {
        let renderer = support::renderer(&device, &queue, extent);
        let mut state =
            OcclusionProducer::new(ResourceBudget::with_initial(1024 * 1024 * 1024, 0).0);
        let plan = support::plan(&state, &renderer, &device, extent, 1).unwrap();
        support::commit(&mut state, &renderer, &device, plan);
        let mut pool = FrameUploadPool::new(&device, 65536, 8);
        let (encoder, main, work) =
            support::encode(&mut state, &renderer, &device, &mut pool, Some(extent));
        queue.submit([encoder.finish()]);
        readback::wait(&device);
        let mut views = state.test_views();
        let view = views.pop().unwrap();
        let depth = readback::texture(&device, &queue, &view.depth.0, 0, extent);
        let main = readback::texture(&device, &queue, &main.unwrap(), 0, extent);
        let prefix = format!("e41-m1-{}x{}", extent[0], extent[1]);
        let mut expected: Vec<_> = depth
            .iter()
            .map(|&b| {
                let d = f32::from_bits(b);
                if (f32::MIN_POSITIVE..=1.0).contains(&d) {
                    b
                } else {
                    0
                }
            })
            .collect();
        let mut levels = Vec::with_capacity(view.mips.len());
        for (level, &mip) in view.mips.iter().enumerate() {
            if level > 0 {
                expected = reduce(&expected, view.mips[level - 1], mip);
            }
            let actual = readback::texture(&device, &queue, &view.hzb.0, level as u32, mip);
            levels.push((mip, actual, expected.clone()));
        }
        let catalog = state.test_catalog_buffers().unwrap();
        let stats = state.stats();
        let actual_args = super::super::visibility::read_buffer(
            &device,
            &queue,
            &catalog[3].0,
            0,
            u64::from(stats.seed_bins) * 20,
        );
        let bins = super::super::visibility::read_buffer(
            &device,
            &queue,
            &catalog[1].0,
            0,
            u64::from(stats.seed_bins) * 32,
        );
        // 此fixture所有来源都满足GPU资格；不可把这里的期望当生产已提交实例诊断。
        let expected_args: Vec<_> = bins
            .as_chunks::<8>()
            .0
            .iter()
            .flat_map(|bin| [bin[3], bin[1], bin[2], 0, 0])
            .collect();
        // 首个图像/ABI断言前保存全部实际、参考和配置，失败原件只追加，绝不覆盖。
        super::super::image::save(&format!("{prefix}-configuration"), "txt", format!(
            "slot={} extent={extent:?} rect=[0,0,{},{}] mesh_revision=1 display=Shaded\nseed_candidates={} seed_bins={} work={work:?}\nbin_stride_u32=8 args_stride_u32=5 actual_storage=true\nmin_reference=actual_reverse_depth odd_axis_each_output_three_children_overlap; not_query_footprint_proof\n",
            view.slot, extent[0], extent[1], stats.seed_candidates, stats.seed_bins,
        ).as_bytes());
        save_bits(&format!("{prefix}-depth-actual"), &depth);
        save_bits(&format!("{prefix}-depth-main-reference"), &main);
        save_bits(&format!("{prefix}-bins-actual"), &bins);
        save_bits(&format!("{prefix}-args-actual"), &actual_args);
        save_bits(&format!("{prefix}-args-expected"), &expected_args);
        for (level, (_, actual, expected)) in levels.iter().enumerate() {
            save_bits(&format!("{prefix}-mip{level}-actual"), actual);
            save_bits(&format!("{prefix}-mip{level}-expected"), expected);
        }
        work.assert_actual();
        assert_eq!(view.slot, 0);
        assert_eq!(view.extent, extent);
        assert_eq!(depth, main, "shared/invariant实际depth不一致：{extent:?}");
        if extent == [64, 64] {
            assert!(depth.iter().filter(|&&v| f32::from_bits(v) > 0.0).count() > 16);
        }
        for (level, (_, actual, expected)) in levels.iter().enumerate() {
            assert_eq!(
                actual, expected,
                "实际NPOT min执行错误：{extent:?} mip{level}"
            );
        }
        assert_eq!(
            actual_args, expected_args,
            "本fixture全部Opaque非交互来源应由GPU实际选入"
        );
        assert!(stats.recorded);
    }
}

fn reduce(source: &[u32], [width, height]: [u32; 2], [next_w, next_h]: [u32; 2]) -> Vec<u32> {
    // odd轴每个输出都覆盖3child且相邻输出重叠；来自实际depth的参考仅检查min执行。
    // 不计算CPU候选可见性或光栅覆盖，更不证明未来query footprint包围。
    let mut target = Vec::with_capacity((next_w * next_h) as usize);
    for y in 0..next_h {
        for x in 0..next_w {
            let xs = if width > 1 && width % 2 == 1 { 3 } else { 2 };
            let ys = if height > 1 && height % 2 == 1 { 3 } else { 2 };
            let mut value = 1.0_f32;
            for cy in 0..ys {
                for cx in 0..xs {
                    let sx = (2 * x + cx).min(width - 1);
                    let sy = (2 * y + cy).min(height - 1);
                    value = value.min(f32::from_bits(source[(sy * width + sx) as usize]));
                }
            }
            target.push(value.to_bits());
        }
    }
    target
}

fn save_bits(name: &str, values: &[u32]) {
    let bytes: Vec<_> = values.iter().flat_map(|bits| bits.to_le_bytes()).collect();
    super::super::image::save(name, "u32le", &bytes);
}
