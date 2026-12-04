//! 冷bind矩阵与受控f64乘法；动画时间/曲线始终由原求值器拥有。
use super::budget::invalid;
use crate::canvas_wgpu::CanvasRenderError;
pub(super) type Matrix = [[f64; 4]; 4];
type BindPose = (Vec<Matrix>, Vec<Vec<Matrix>>);
pub(super) const IDENTITY: Matrix = [
    [1., 0., 0., 0.],
    [0., 1., 0., 0.],
    [0., 0., 1., 0.],
    [0., 0., 0., 1.],
];
pub(super) fn multiply(a: Matrix, b: Matrix) -> Matrix {
    std::array::from_fn(|c| std::array::from_fn(|r| (0..4).map(|k| a[k][r] * b[c][k]).sum()))
}
pub(super) fn narrow(value: Matrix) -> Result<[[f32; 4]; 4], CanvasRenderError> {
    if value.iter().flatten().any(|x| !x.is_finite())
        || value[0][3] != 0.
        || value[1][3] != 0.
        || value[2][3] != 0.
        || value[3][3] != 1.
    {
        return Err(invalid("动态姿态必须有限仿射，不能上传projective palette"));
    }
    let out = value.map(|c| c.map(|v| v as f32));
    if out
        .iter()
        .flatten()
        .any(|x| !x.is_finite() || x.abs() > f32::MAX / 64.0)
    {
        return Err(invalid("动态姿态超出有限f32"));
    }
    Ok(out)
}
fn local(transform: &xor_asset::ModelNodeTransform) -> Matrix {
    match transform {
        xor_asset::ModelNodeTransform::Matrix(v) => *v,
        xor_asset::ModelNodeTransform::Trs {
            translation,
            rotation,
            scale,
        } => {
            let [x, y, z, w] = rotation.map(f64::from);
            let [sx, sy, sz] = scale.map(f64::from);
            [
                [
                    (1. - 2. * (y * y + z * z)) * sx,
                    2. * (x * y + w * z) * sx,
                    2. * (x * z - w * y) * sx,
                    0.,
                ],
                [
                    2. * (x * y - w * z) * sy,
                    (1. - 2. * (x * x + z * z)) * sy,
                    2. * (y * z + w * x) * sy,
                    0.,
                ],
                [
                    2. * (x * z + w * y) * sz,
                    2. * (y * z - w * x) * sz,
                    (1. - 2. * (x * x + y * y)) * sz,
                    0.,
                ],
                [
                    f64::from(translation[0]),
                    f64::from(translation[1]),
                    f64::from(translation[2]),
                    1.,
                ],
            ]
        }
    }
}
/// 冷安装没动画组件时仍执行真实bind节点；不创建第二clip播放器或逐帧遍历节点。
pub(super) fn bind_pose(
    source: &xor_asset::ModelDynamicScene,
) -> Result<BindPose, CanvasRenderError> {
    let count = source.nodes.len();
    let mut globals = Vec::new();
    globals
        .try_reserve_exact(count)
        .map_err(|_| invalid("bind节点分配失败"))?;
    globals.resize(count, IDENTITY);
    let mut marks = Vec::new();
    marks
        .try_reserve_exact(count)
        .map_err(|_| invalid("bind拓扑标记分配失败"))?;
    marks.resize(count, 0u8);
    let mut root = IDENTITY;
    for (axis, column) in root.iter_mut().enumerate().take(3) {
        column[axis] = f64::from(source.import_scale);
    }
    for start in 0..count {
        if marks[start] == 2 {
            continue;
        }
        let mut path = Vec::new();
        path.try_reserve(count)
            .map_err(|_| invalid("bind父路径分配失败"))?;
        let mut cursor = Some(start);
        while let Some(index) = cursor {
            let node = source
                .nodes
                .get(index)
                .ok_or_else(|| invalid("动态父目录越界"))?;
            if marks[index] == 2 {
                break;
            }
            if marks[index] == 1 {
                return Err(invalid("动态节点存在父循环"));
            }
            marks[index] = 1;
            path.push(index);
            cursor = node.parent.map(|v| v as usize);
        }
        for index in path.into_iter().rev() {
            let node = &source.nodes[index];
            globals[index] = multiply(
                node.parent.map_or(root, |p| globals[p as usize]),
                local(&node.local),
            );
            narrow(globals[index])?;
            marks[index] = 2;
        }
    }
    let banks = source
        .skins
        .iter()
        .map(|s| {
            s.joints
                .iter()
                .zip(&s.inverse_bind_matrices)
                .map(|(&joint, &inverse)| {
                    let value = multiply(
                        *globals
                            .get(joint as usize)
                            .ok_or_else(|| invalid("bind joint越界"))?,
                        inverse,
                    );
                    narrow(value)?;
                    Ok(value)
                })
                .collect::<Result<Vec<_>, CanvasRenderError>>()
        })
        .collect::<Result<Vec<_>, CanvasRenderError>>()?;
    Ok((globals, banks))
}
