//! 独立保存R57八角原算法；新支持点门必须保守包含旧门，并测同输入CPU成本。
use super::*;
use std::hint::black_box;
use web_time::Instant;

fn old_eight_corners(
    minimum: [f32; 3],
    maximum: [f32; 3],
    model: [[f32; 4]; 4],
    projection: [[f32; 4]; 4],
) -> bool {
    if minimum
        .into_iter()
        .chain(maximum)
        .chain(model.into_iter().flatten())
        .chain(projection.into_iter().flatten())
        .any(|v| !v.is_finite())
        || (0..3).any(|i| minimum[i] > maximum[i])
    {
        return true;
    }
    let mut maxima = [f64::NEG_INFINITY; 6];
    let mut error = 0.0_f64;
    for corner in 0..8 {
        let point: [f64; 4] = std::array::from_fn(|i| {
            if i == 3 {
                1.
            } else {
                f64::from(if corner & (1 << i) == 0 {
                    minimum[i]
                } else {
                    maximum[i]
                })
            }
        });
        let world: [f64; 4] =
            std::array::from_fn(|r| (0..4).map(|c| f64::from(model[c][r]) * point[c]).sum());
        let clip: [f64; 4] =
            std::array::from_fn(|r| (0..4).map(|c| f64::from(projection[c][r]) * world[c]).sum());
        let distances = [
            clip[3] + clip[0],
            clip[3] - clip[0],
            clip[3] + clip[1],
            clip[3] - clip[1],
            clip[2],
            clip[3] - clip[2],
        ];
        error = error.max(0.00001 * (clip.iter().map(|v| v.abs()).sum::<f64>() + 1.));
        for (max, distance) in maxima.iter_mut().zip(distances) {
            *max = max.max(distance);
        }
    }
    !maxima.iter().any(|&distance| distance < -error)
}

#[test]
fn terrain_patch_clip_support_identity_rotated_negative_scale_large_translation_and_contact_preserve_old_oracle(
) {
    let projection = Mat4::orthographic_rh(-4., 4., -3., 3., 0.1, 100.)
        * Mat4::look_at_rh(Vec3::new(0., 4., 8.), Vec3::ZERO, Vec3::Y);
    let models = [
        Mat4::IDENTITY,
        Mat4::from_scale_rotation_translation(
            Vec3::new(-1.2, 0.7, 2.),
            Quat::from_rotation_y(0.6),
            Vec3::new(1., 0., 0.),
        ),
    ];
    for origin in [0., 100_000_000.] {
        let shift = Mat4::from_translation(Vec3::new(origin, origin, origin));
        let p = columns(projection * shift.inverse());
        let context = ClipContext::new(p);
        for model in models {
            for x in [-30., -4., -1., 0., 1., 4., 30.] {
                let m = columns(shift * Mat4::from_translation(Vec3::X * x) * model);
                let minimum = [-1., -0.2, -2.];
                let maximum = [1., 0.3, 2.];
                let old = old_eight_corners(minimum, maximum, m, p);
                let new = context.intersects(minimum, maximum, m);
                assert!(!old || new, "新误差门不得错删旧可见项；包括大平移取消误差");
                if origin == 0. {
                    assert_eq!(new, old, "清晰内/外域必须保持准确剔除");
                }
            }
        }
    }
    let p = columns(Mat4::IDENTITY);
    let context = ClipContext::new(p);
    assert!(context.intersects([1., 0., 0.2], [1., 0., 0.2], p));
    let mut invalid = p;
    invalid[0][0] = f32::NAN;
    assert!(context.intersects([0.; 3], [1.; 3], invalid));
    assert!(ClipContext::new(invalid).intersects([0.; 3], [1.; 3], p));
    assert!(context.intersects([1.; 3], [0.; 3], p));
}

#[test]
fn terrain_patch_clip_support_same_1024_patch_input_reports_old_eight_corner_and_support_cpu_cost()
{
    let boxes: Vec<_> = (0..1024)
        .map(|i| {
            let x = (i % 32) as f32 * 125. - 2000.;
            let z = (i / 32) as f32 * 125. - 2000.;
            ([x, -10., z], [x + 125., 30., z + 125.])
        })
        .collect();
    let views: Vec<_> = [-500., 500.]
        .into_iter()
        .map(|x| {
            columns(
                Mat4::orthographic_rh(-300., 300., -300., 300., 0.1, 1000.)
                    * Mat4::look_at_rh(Vec3::new(x, 300., 0.), Vec3::new(x, 0., 0.), Vec3::Z),
            )
        })
        .collect();
    let model = columns(Mat4::IDENTITY);
    let old_start = Instant::now();
    let old: Vec<_> = views
        .iter()
        .flat_map(|p| {
            boxes.iter().map(move |&(lo, hi)| {
                old_eight_corners(
                    black_box(lo),
                    black_box(hi),
                    black_box(model),
                    black_box(*p),
                )
            })
        })
        .collect();
    let old_ns = old_start.elapsed().as_nanos();
    let new_start = Instant::now();
    let mut new = Vec::with_capacity(old.len());
    for p in &views {
        let context = ClipContext::new(black_box(*p));
        for &(lo, hi) in &boxes {
            new.push(context.intersects(black_box(lo), black_box(hi), black_box(model)));
        }
    }
    let new_ns = new_start.elapsed().as_nanos();
    assert_eq!(
        new, old,
        "同有界输入独立八角oracle；计时不代替实际Main编码/GPU测量"
    );
    assert!(new.iter().any(|&v| v) && new.iter().any(|&v| !v));
    eprintln!(
        "R58_CPU_CLIP_COST patch_count=1024 view_count=2 old_eight_corner_ns={old_ns} support_ns={new_ns} scope=cpu_only_same_input_not_native_gpu"
    );
}
