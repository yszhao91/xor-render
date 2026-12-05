//! 固定投影sphere/square与texel snapping；未来root只扩深度，不扫描所有对象。
use super::split::invalid;
use crate::canvas_wgpu::{scene::bounds::SceneAabb, views::FrustumSlice, CanvasRenderError};
use crate::production::ShadowCascadeSettings;
use rcmg_core::Mat4;
use rcmg_game::Vec4;

/// 已发布级联的世界格点与切线；只随成功帧移交，不进 GPU ABI。
#[derive(Clone, Copy, Debug)]
pub(super) struct ShadowAnchor {
    pub(super) origin: [f64; 3],
    right: [f64; 3],
    world_texel: f64,
}

pub(super) struct FittedCascade {
    pub(super) anchor: ShadowAnchor,
    pub(super) matrix: [[f32; 4]; 4],
    pub(super) bias_texel: [f32; 4],
}

pub(super) fn prepare(
    slice: FrustumSlice,
    direction: [f32; 3],
    bounds: Option<SceneAabb>,
    resolution: u32,
    settings: ShadowCascadeSettings,
    previous: Option<ShadowAnchor>,
) -> Result<FittedCascade, CanvasRenderError> {
    let local_center = center(&slice.view_corners);
    let center = center(&slice.world_corners);
    let radius = slice
        .view_corners
        .iter()
        .map(|p| length(sub(*p, local_center)))
        .fold(0.0_f64, f64::max);
    // PCF半径1、Linear比较半texel、法线位移和中心snap半texel全部保守覆盖。
    let guard_texels = 2.0 + f64::from(settings.normal_bias_texels);
    let scale = 1.0 - 2.0 * guard_texels / f64::from(resolution);
    let radius = radius / scale;
    let world_texel = 2.0 * radius / f64::from(resolution);
    if scale <= 0.0 || !radius.is_finite() || radius <= 0.0 || world_texel <= 0.0 {
        return Err(invalid(
            "级联sphere及filter guard必须有限且可容纳实际分辨率",
        ));
    }
    // 裁剪、镜头、级联覆盖或分辨率可改变物理格距；旧格心不能定义新栅格的相位。
    let previous = previous.filter(|last| last.world_texel == world_texel);
    let forward = normalized(direction.map(f64::from))?;
    let candidate_up = if forward[1].abs() > 0.95 {
        [0.0, 0.0, 1.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    // 投影上帧光切线使太阳跨越近天顶时也连续。首次进入或光向大幅跳转时才选世界轴。
    let tangent = previous.map(|last| {
        let along = dot(last.right, forward);
        if along.abs() <= f64::EPSILON {
            last.right
        } else {
            std::array::from_fn(|i| last.right[i] - along * forward[i])
        }
    });
    let right = normalized(
        tangent
            .filter(|v| length(*v) > 1e-6)
            .unwrap_or_else(|| cross(forward, candidate_up)),
    )?;
    let up = cross(right, forward);
    // 世界原点可能相距数公里。以最近已发布格点为旋转中心，使移动太阳
    // 对本地阴影的影响只与本地尺度有关。沿光面只平移整纹素，不会在行走时切换格相位。
    let origin = if let Some(last) = previous {
        let delta = sub(center, last.origin);
        let x = (dot(delta, right) / world_texel).round() * world_texel;
        let y = (dot(delta, up) / world_texel).round() * world_texel;
        let z = dot(delta, forward);
        std::array::from_fn(|i| last.origin[i] + x * right[i] + y * up[i] + z * forward[i])
    } else {
        center
    };
    let snap_x = dot(origin, right);
    let snap_y = dot(origin, up);
    let mut min_z = f64::INFINITY;
    let mut max_z = f64::NEG_INFINITY;
    for point in slice.world_corners {
        extend(point, forward, &mut min_z, &mut max_z);
    }
    if let Some(bounds) = bounds {
        for bits in 0..8 {
            let point = std::array::from_fn(|axis| {
                f64::from(if bits & (1 << axis) == 0 {
                    bounds.minimum[axis]
                } else {
                    bounds.maximum[axis]
                })
            });
            extend(point, forward, &mut min_z, &mut max_z);
        }
    }
    let z_guard =
        (f64::from(settings.normal_bias_texels) + f64::from(settings.receiver_bias_texels) + 1.0)
            * world_texel;
    min_z -= z_guard;
    max_z += z_guard;
    let span = max_z - min_z;
    if !span.is_finite() || span <= 0.0 {
        return Err(invalid("级联receiver/caster深度范围必须有限且非退化"));
    }
    // 直接构造正交列矩阵，避免巨大eye的look_at减法；GPU深度为0..1。
    let mut columns = [[0.0_f32; 4]; 4];
    for axis in 0..3 {
        columns[axis] = [
            (right[axis] / radius) as f32,
            (up[axis] / radius) as f32,
            (forward[axis] / span) as f32,
            0.0,
        ];
    }
    columns[3] = [
        (-snap_x / radius) as f32,
        (-snap_y / radius) as f32,
        (-min_z / span) as f32,
        1.0,
    ];
    let [x, y, z, w] = columns.map(|c| Vec4::new(c[0], c[1], c[2], c[3]));
    let matrix = Mat4::from_cols(x, y, z, w);
    let inverse = matrix.inverse();
    let bias_texel = [
        world_texel as f32,
        (1.0 / span) as f32,
        settings.normal_bias_texels,
        settings.receiver_bias_texels,
    ];
    if !crate::canvas::author_camera::finite_matrix(matrix)
        || !crate::canvas::author_camera::finite_matrix(inverse)
        || !bias_texel.into_iter().all(f32::is_finite)
        || bias_texel[0] <= 0.0
        || bias_texel[1] <= 0.0
    {
        return Err(invalid("级联矩阵与texel窄化后必须有限且可逆"));
    }
    Ok(FittedCascade {
        anchor: ShadowAnchor {
            origin,
            right,
            world_texel,
        },
        matrix: columns,
        bias_texel,
    })
}

fn center(points: &[[f64; 3]; 8]) -> [f64; 3] {
    std::array::from_fn(|axis| points.iter().map(|p| p[axis] / 8.0).sum())
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}
fn length(v: [f64; 3]) -> f64 {
    dot(v, v).sqrt()
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn normalized(v: [f64; 3]) -> Result<[f64; 3], CanvasRenderError> {
    let length = length(v);
    if !length.is_finite() || length <= 0.0 {
        return Err(invalid("级联灯方向与固定basis必须有限且非零"));
    }
    Ok(v.map(|v| v / length))
}
fn extend(point: [f64; 3], forward: [f64; 3], min: &mut f64, max: &mut f64) {
    let value = dot(point, forward);
    *min = (*min).min(value);
    *max = (*max).max(value);
}
