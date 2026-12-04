//! 标准RH零到一局部影投影，明确独立于主相机Reverse-Z。
use crate::canvas_scene::{CanvasLightKind, CanvasSceneLight};
pub(super) fn matrices(light: &CanvasSceneLight) -> Vec<[[f32; 4]; 4]> {
    let position = light.position.map(f64::from);
    let far = f64::from(light.range);
    // 近端最多一厘米；远范围增大不额外排除灯旁的合法投影物。
    let near = (far * 0.001).min(0.01);
    let directions = if light.kind == CanvasLightKind::Point {
        vec![
            ([1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
            ([-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
            ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            ([0.0, -1.0, 0.0], [0.0, 0.0, -1.0]),
            ([0.0, 0.0, 1.0], [0.0, -1.0, 0.0]),
            ([0.0, 0.0, -1.0], [0.0, -1.0, 0.0]),
        ]
    } else {
        let d = unit(light.direction.map(f64::from)).unwrap_or([0.0, -1.0, 0.0]);
        let up = if d[1].abs() > 0.95 {
            [0.0, 0.0, 1.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        vec![(d, up)]
    };
    let half_angle = if light.kind == CanvasLightKind::Point {
        std::f64::consts::FRAC_PI_4
    } else {
        f64::from(light.spot_outer_angle_degrees).to_radians()
    };
    let focal = 1.0 / half_angle.tan();
    let p = [
        [focal, 0.0, 0.0, 0.0],
        [0.0, focal, 0.0, 0.0],
        [0.0, 0.0, far / (near - far), -1.0],
        [0.0, 0.0, far * near / (near - far), 0.0],
    ];
    directions
        .into_iter()
        .map(|(d, up)| {
            let f = unit(d).expect("有限局部灯方向");
            let r = unit(cross(f, up)).expect("不平行的阴影上方向");
            let u = cross(r, f);
            let v = [
                [r[0], u[0], -f[0], 0.0],
                [r[1], u[1], -f[1], 0.0],
                [r[2], u[2], -f[2], 0.0],
                [-dot(r, position), -dot(u, position), dot(f, position), 1.0],
            ];
            std::array::from_fn(|c| {
                std::array::from_fn(|row| (0..4).map(|k| p[k][row] * v[c][k]).sum::<f64>() as f32)
            })
        })
        .collect()
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.into_iter().zip(b).map(|(a, b)| a * b).sum()
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let l = dot(v, v).sqrt();
    (l.is_finite() && l > f64::EPSILON).then(|| v.map(|x| x / l))
}
