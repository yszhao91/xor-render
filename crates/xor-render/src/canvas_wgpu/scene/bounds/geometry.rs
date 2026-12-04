//! 局部几何边界及仿射世界变换。包围体不依赖对象原点位于网格内部。
use super::*;
use xor_math::Mat4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::canvas_wgpu::scene) struct Aabb {
    pub(in crate::canvas_wgpu::scene) minimum: [f32; 3],
    pub(in crate::canvas_wgpu::scene) maximum: [f32; 3],
    /// 静态源有限f32几何的模型误差界；None表示未知/形变，M2不得猜零。
    pub(in crate::canvas_wgpu::scene) occlusion_padding: Option<f32>,
}

impl Aabb {
    pub(super) fn from_points(points: impl Iterator<Item = [f32; 3]>) -> Option<Self> {
        let mut result = None;
        for point in points {
            if point.iter().any(|value| !value.is_finite()) {
                return Some(Self {
                    minimum: [f32::NAN; 3],
                    maximum: [f32::NAN; 3],
                    occlusion_padding: None,
                });
            }
            result = Self::merge(
                result,
                Some(Self {
                    minimum: point,
                    maximum: point,
                    occlusion_padding: Some(0.0),
                }),
            );
        }
        result
    }

    pub(super) fn merge(a: Option<Self>, b: Option<Self>) -> Option<Self> {
        match (a, b) {
            (Some(a), Some(b)) => Some(Self {
                minimum: core::array::from_fn(|axis| a.minimum[axis].min(b.minimum[axis])),
                maximum: core::array::from_fn(|axis| a.maximum[axis].max(b.maximum[axis])),
                occlusion_padding: a
                    .occlusion_padding
                    .zip(b.occlusion_padding)
                    .map(|(x, y)| x.max(y)),
            }),
            (Some(a), None) | (None, Some(a)) => Some(a),
            _ => None,
        }
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn corners(self) -> [[f32; 3]; 8] {
        core::array::from_fn(|bits| {
            core::array::from_fn(|axis| {
                if bits & (1 << axis) == 0 {
                    self.minimum[axis]
                } else {
                    self.maximum[axis]
                }
            })
        })
    }
}

pub(super) fn world_bounds(
    local: Option<Aabb>,
    object: &CanvasSceneObject,
) -> Result<Option<Aabb>, CanvasRenderError> {
    let Some(local) = local else { return Ok(None) };
    world_bounds_prepared(Some(local), object_transform(object), object)
}

/// 仿射区间端点求界，支持旋转/镜像/非均匀缩放；不重复变换八个角点。
/// 与 Mat4*Vec4 相同按 x/y/z/平移顺序累加，避免中心/半径法在大偏移处的消减。
pub(super) fn world_bounds_prepared(
    local: Option<Aabb>,
    transform: Mat4,
    object: &CanvasSceneObject,
) -> Result<Option<Aabb>, CanvasRenderError> {
    prepared_id(local, transform, &object.id)
}

fn prepared_id(
    local: Option<Aabb>,
    transform: Mat4,
    object_id: &str,
) -> Result<Option<Aabb>, CanvasRenderError> {
    let Some(local) = local else { return Ok(None) };
    let columns = [transform.x_axis, transform.y_axis, transform.z_axis];
    let products = core::array::from_fn::<_, 3, _>(|axis| {
        (
            columns[axis] * local.minimum[axis],
            columns[axis] * local.maximum[axis],
        )
    });
    let minimum = ((products[0].0.min(products[0].1) + products[1].0.min(products[1].1))
        + products[2].0.min(products[2].1))
        + transform.w_axis;
    let maximum = ((products[0].0.max(products[0].1) + products[1].0.max(products[1].1))
        + products[2].0.max(products[2].1))
        + transform.w_axis;
    let mut bound = Aabb {
        minimum: [minimum.x, minimum.y, minimum.z],
        maximum: [maximum.x, maximum.y, maximum.z],
        occlusion_padding: None,
    };
    // min/max 不能掩盖非法载荷；输入与结果分别检查，极端/无效数值仍拒绝整包。
    if local
        .minimum
        .iter()
        .chain(&local.maximum)
        .any(|value| !value.is_finite())
        || bound
            .minimum
            .iter()
            .chain(&bound.maximum)
            .any(|value| !value.is_finite() || value.abs() > f32::MAX / 64.0)
    {
        return Err(CanvasRenderError::InvalidSceneInstance {
            object_id: object_id.to_owned(),
            reason: "实际网格世界边界超出有限浮点投影范围",
        });
    }
    bound.occlusion_padding = super::occlusion_certificate::padding(local, transform, bound);
    Ok(Some(bound))
}

/// 交互宽相复用同一仿射端点求界与原乘法误差政策，向外舍入；不借Native1px作世界padding。
pub(in crate::canvas_wgpu) fn query_bounds(
    bounds: [[f32; 3]; 2],
    matrix: Mat4,
    id: &str,
) -> Result<[[f32; 3]; 2], CanvasRenderError> {
    let columns = [matrix.x_axis, matrix.y_axis, matrix.z_axis, matrix.w_axis];
    if !(0..3).all(|i| {
        bounds[0][i].is_finite() && bounds[1][i].is_finite() && bounds[0][i] <= bounds[1][i]
    }) || !columns
        .iter()
        .all(|v| v.to_array().iter().all(|x| x.is_finite()))
        || [
            matrix.x_axis.w,
            matrix.y_axis.w,
            matrix.z_axis.w,
            matrix.w_axis.w,
        ] != [0., 0., 0., 1.]
    {
        return Err(CanvasRenderError::InvalidSceneInstance {
            object_id: id.to_owned(),
            reason: "交互边界要求有限有序盒及仿射矩阵",
        });
    }
    let local = Aabb {
        minimum: bounds[0],
        maximum: bounds[1],
        occlusion_padding: Some(0.),
    };
    let world = prepared_id(Some(local), matrix, id)?.expect("有限显式局部盒必须产生结果");
    let padding =
        world
            .occlusion_padding
            .ok_or_else(|| CanvasRenderError::InvalidSceneInstance {
                object_id: id.to_owned(),
                reason: "交互世界边界没有保守乘法误差",
            })?;
    let result = [
        world.minimum.map(|v| (v - padding).next_down()),
        world.maximum.map(|v| (v + padding).next_up()),
    ];
    if result.iter().flatten().any(|v| !v.is_finite()) {
        return Err(CanvasRenderError::InvalidSceneInstance {
            object_id: id.to_owned(),
            reason: "交互边界向外扩展溢出",
        });
    }
    Ok(result)
}

#[cfg(test)]
mod query_tests;
