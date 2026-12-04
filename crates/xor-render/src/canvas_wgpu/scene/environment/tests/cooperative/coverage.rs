use super::support::*;

#[test]
fn sixty_four_lanes_times_ninety_six_batches_cover_all_source32_cells_once() {
    let mut cells = vec![0_u8; 6 * 32 * 32];
    let mut lane_counts = [0_u32; 64];
    for (lane, lane_count) in lane_counts.iter_mut().enumerate() {
        for batch in 0..96 {
            let index = batch * 64 + lane;
            let face = index / (32 * 32);
            let within_face = index % (32 * 32);
            let (x, y) = (within_face % 32, within_face / 32);
            assert!(face < 6 && x < 32 && y < 32);
            assert_eq!(face * 1024 + y * 32 + x, index);
            cells[index] += 1;
            *lane_count += 1;
        }
    }
    assert!(cells.iter().all(|&count| count == 1));
    assert_eq!(lane_counts, [96; 64]);
    // 用集合并独立验证六层树：每层只能合并不相交lane，最终恰好覆盖64路。
    // 这是整数分工合同，不宣称浮点舍入误差界或GPU计算已通过。
    let mut lane_sets = std::array::from_fn::<u64, 64, _>(|lane| 1_u64 << lane);
    for stride in [32, 16, 8, 4, 2, 1] {
        for lane in 0..stride {
            assert_eq!(lane_sets[lane] & lane_sets[lane + stride], 0);
            let other = lane_sets[lane + stride];
            lane_sets[lane] |= other;
        }
    }
    assert_eq!(lane_sets[0], u64::MAX);
}

#[test]
fn actual_both_mode_dispatches_keep_two_stripes_and_each_diffuse_output_once() {
    let caps = capabilities(Default::default());
    for width in [1024, 4096] {
        let layout = layout(&caps, width);
        for dispatch in [DiffuseDispatch::SerialPixels, DiffuseDispatch::Workgroup64] {
            let plan = RecipePlan::new_with_dispatch(
                &layout,
                &caps,
                true,
                DEFAULT_MAX_EVALUATIONS,
                dispatch,
            )
            .unwrap();
            let diffuse: Vec<_> = plan
                .recipes
                .iter()
                .filter(|r| r.kind == RecipeKind::Diffuse)
                .collect();
            assert_eq!(diffuse.len(), 12);
            let mut outputs = vec![0_u8; 6 * 32 * 32];
            let mut stripe_counts = [[0_u8; 2]; 6];
            for recipe in diffuse {
                let [w, h, face, source_mip] = recipe.params.extent_face_mip;
                let [samples, x, y, dest_mip] = recipe.params.counts_origin;
                assert_eq!((w, h, samples, source_mip, dest_mip), (32, 32, 6144, 0, 0));
                assert_eq!(x, 0);
                assert!(y == 0 || y == 16);
                assert!(face < 6);
                stripe_counts[face as usize][(y / 16) as usize] += 1;
                let pixels_per_group = match dispatch {
                    DiffuseDispatch::SerialPixels => 8,
                    DiffuseDispatch::Workgroup64 => 1,
                };
                let end_x = x + recipe.groups[0] * pixels_per_group;
                let end_y = y + recipe.groups[1] * pixels_per_group;
                assert_eq!((end_x, end_y - y, recipe.groups[2]), (32, 16, 1));
                assert_eq!(recipe.evaluations, 32 * 16 * 6144);
                for py in y..end_y {
                    for px in x..end_x {
                        outputs[(face * 1024 + py * 32 + px) as usize] += 1;
                    }
                }
            }
            assert_eq!(stripe_counts, [[1; 2]; 6]);
            assert!(outputs.iter().all(|&count| count == 1));
            assert_eq!(outputs.len(), 6144);
        }
    }
}
