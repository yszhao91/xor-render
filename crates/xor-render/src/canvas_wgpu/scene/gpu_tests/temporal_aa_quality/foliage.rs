//! 亚像素叶片替身。用同一批已提交的未解析 HDR 作基准，移动时先按真实相机位移对齐。
use super::*;

#[test]
#[ignore = "真实GPU：静止及水平、垂直移动的亚像素轮廓八相位稳定性"]
fn temporal_aa_thin_coverage_is_stable_with_fixed_and_moving_camera() {
    let context = fixture::context();
    for step in [0usize, 1, 2, 3] {
        let (delta, darkness) = sequence(&context, step, 0.005);
        eprintln!("leaf motion_case={step}, delta={delta:?}, darkness={darkness:?}");
        assert!(
            delta[0] > 0. && delta[1] < delta[0] * 0.85,
            "轮廓跳动没有收敛"
        );
        // 固定旧实现的八相位实测值。允许半精度取整带来的小量跨设备差异，
        // 但不能因比原始未解析画面好就接受相对于已交付版本更严重的跳变。
        let baseline = [31.359375, 33.390625, 39.31640625, 31.3984375];
        assert!(
            delta[1] <= baseline[step] * 1.01,
            "轮廓相对已交付基线退化，运动组 {step}，本次 {}，基线 {}",
            delta[1],
            baseline[step]
        );
        assert!(
            (0.80..1.20).contains(&(darkness[1] / darkness[0])),
            "不得通过移除叶片来减少闪烁"
        );
    }
}

#[test]
#[ignore = "真实 GPU：小数像素横向、纵向移动，逐相位统计亮度跳变和遮盖量"]
fn moving_subpixel_edges_keep_visible_coverage() {
    let context = fixture::context();
    // 由原严格拒绝路径在两个后端独立测得。保留各方向阈值，不能用平均数掩盖某一速度恶化。
    let strict = [
        [39.5859375, 32.7109375],
        [39.5859375, 33.13671875],
        [35.95703125, 33.37109375],
    ];
    for (index, shift) in [0.25f32, 0.5, 0.75].into_iter().enumerate() {
        for step in [2, 3] {
            let (delta, darkness) = sequence(&context, step, shift * 0.05);
            eprintln!("subpixel case={step} shift={shift} delta={delta:?} darkness={darkness:?}");
            assert!(
                delta[1] <= strict[index][step - 2] * 1.01,
                "横向或纵向闪烁超过严格拒绝基准"
            );
            assert!(delta[1].is_finite() && (0.80..1.20).contains(&(darkness[1] / darkness[0])));
        }
    }
}

fn sequence(context: &Arc<GpuContext>, step: usize, offset: f32) -> ([f64; 2], [f64; 2]) {
    let (mut scene, assets) = geometry::data(false);
    // 2.4 m 视野高、48 像素，原细条宽 0.0325 m，投影为 0.65 像素。
    scene.objects[0].material.inline_textures = Default::default();
    scene.objects[0].material.inline_surface.base_color = [0.88, 0.93, 1., 1.];
    scene.objects[1].material.inline_surface.base_color = [0.04, 0.16, 0.05, 1.];
    let mut renderer = fixture::renderer(context, &scene, &assets, SceneMsaaMode::Disabled, true);
    let mut last: Option<[Vec<f64>; 2]> = None;
    let mut delta = [0.; 2];
    let mut darkness = [0.; 2];
    for phase in 0..9 {
        let mut requests = fixture::requests(1, true);
        let camera = &mut requests[0].view_camera.as_mut().unwrap().camera;
        // 第三组交替微移 0.1 像素，观察双线性历史跨过细条两侧时的跳变。
        let shift = if step >= 2 { 0 } else { phase * step };
        camera.position[0] = shift as f32 * 0.05;
        if step == 2 {
            camera.position[0] += (phase % 2) as f32 * offset;
        }
        camera.target.as_mut().unwrap()[0] = camera.position[0];
        // 仅 Y 轴有小数位移。中心横截面仍贯穿叶片，X 轴零权重邻点不能参与历史读取。
        if step == 3 {
            camera.position[1] = (phase % 2) as f32 * offset;
            camera.target.as_mut().unwrap()[1] = camera.position[1];
        }
        let frame = capture::draw(
            &mut renderer,
            context,
            EXTENT,
            &requests,
            &format!("leaf-{step}-{offset}-{phase}"),
        );
        let rows = [&frame.current, &frame.candidate].map(|src| {
            let colors = oracle::pixels(src);
            (13..37)
                .map(|x| colors[24 * 96 + x - shift][1] * 64.)
                .collect::<Vec<_>>()
        });
        for i in 0..2 {
            if let Some(prev) = &last {
                for (v, p) in rows[i].iter().zip(&prev[i]) {
                    delta[i] += (v - p).abs();
                    darkness[i] += 0.93 - v;
                }
            }
        }
        last = Some(rows);
    }
    (delta, darkness)
}
