//! 列主序f64冷矩阵；不经相机/编辑器clamp改变作者节点。
use super::*;
pub(super) type Matrix = [[f64; 4]; 4];
pub(super) fn identity(scale: f32) -> Matrix {
    [
        [scale.into(), 0.0, 0.0, 0.0],
        [0.0, scale.into(), 0.0, 0.0],
        [0.0, 0.0, scale.into(), 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}
pub(super) fn multiply(a: Matrix, b: Matrix) -> Matrix {
    std::array::from_fn(|column| {
        std::array::from_fn(|row| (0..4).map(|i| a[i][row] * b[column][i]).sum())
    })
}
pub(super) fn local(node: gltf::Node<'_>) -> XorResult<Matrix> {
    let matrix = match node.transform() {
        gltf::scene::Transform::Matrix { matrix } => matrix.map(|column| column.map(f64::from)),
        gltf::scene::Transform::Decomposed {
            translation,
            rotation,
            scale,
        } => {
            let length: f64 = rotation.iter().map(|&v| f64::from(v).powi(2)).sum();
            if !length.is_finite() || (length - 1.0).abs() > 1e-5 {
                return Err(XorError::message("模型节点四元数必须单位长度"));
            }
            // 在f64中构造作者TRS，避免第三方f32矩阵乘法提前溢出/额外舍入。
            let [x, y, z, w] = rotation.map(f64::from);
            let [sx, sy, sz] = scale.map(f64::from);
            [
                [
                    (1.0 - 2.0 * (y * y + z * z)) * sx,
                    2.0 * (x * y + z * w) * sx,
                    2.0 * (x * z - y * w) * sx,
                    0.0,
                ],
                [
                    2.0 * (x * y - z * w) * sy,
                    (1.0 - 2.0 * (x * x + z * z)) * sy,
                    2.0 * (y * z + x * w) * sy,
                    0.0,
                ],
                [
                    2.0 * (x * z + y * w) * sz,
                    2.0 * (y * z - x * w) * sz,
                    (1.0 - 2.0 * (x * x + y * y)) * sz,
                    0.0,
                ],
                [
                    translation[0].into(),
                    translation[1].into(),
                    translation[2].into(),
                    1.0,
                ],
            ]
        }
    };
    validate(matrix, true)?;
    Ok(matrix)
}
fn validate(m: Matrix, decomposable: bool) -> XorResult<()> {
    if !m.iter().flatten().all(|v| v.is_finite())
        || m[0][3] != 0.0
        || m[1][3] != 0.0
        || m[2][3] != 0.0
        || m[3][3] != 1.0
    {
        return Err(XorError::message("模型节点矩阵必须有限affine"));
    }
    let axes = [xyz(m[0]), xyz(m[1]), xyz(m[2])];
    if !determinant(m).is_finite() || determinant(m) == 0.0 {
        return Err(XorError::message("模型节点矩阵不可逆"));
    }
    if decomposable {
        for (a, b) in [(0, 1), (0, 2), (1, 2)] {
            if dot(axes[a], axes[b]).abs()
                > 1e-5 * dot(axes[a], axes[a]).sqrt() * dot(axes[b], axes[b]).sqrt()
            {
                return Err(XorError::message("模型作者matrix含glTF不允许的shear"));
            }
        }
    }
    Ok(())
}
pub(super) fn bake(mesh: &mut MeshData, m: Matrix) -> XorResult<()> {
    validate(m, false)?;
    let det = determinant(m);
    let a = xyz(m[0]);
    let b = xyz(m[1]);
    let c = xyz(m[2]);
    let inverse_t = [
        cross(b, c).map(|v| v / det),
        cross(c, a).map(|v| v / det),
        cross(a, b).map(|v| v / det),
    ];
    for index in 0..mesh.vertices.positions.len() {
        let p = mesh.vertices.positions[index].map(f64::from);
        mesh.vertices.positions[index] = checked(std::array::from_fn(|row| {
            m[3][row] + a[row] * p[0] + b[row] * p[1] + c[row] * p[2]
        }))?;
        let n = unit(apply(
            inverse_t,
            mesh.vertices.normals[index].map(f64::from),
        ))?;
        let tangent = mesh.vertices.tangents[index];
        let t = apply(
            [a, b, c],
            [tangent[0].into(), tangent[1].into(), tangent[2].into()],
        );
        let projection = dot(t, n);
        let t = checked(unit(std::array::from_fn(|i| t[i] - n[i] * projection))?)?;
        mesh.vertices.normals[index] = checked(n)?;
        mesh.vertices.tangents[index] = [t[0], t[1], t[2], tangent[3] * det.signum() as f32];
    }
    if det < 0.0 {
        for triangle in mesh.indices.as_chunks_mut::<3>().0 {
            triangle.swap(1, 2);
        }
    }
    Ok(())
}
fn determinant(m: Matrix) -> f64 {
    dot(xyz(m[0]), cross(xyz(m[1]), xyz(m[2])))
}
fn xyz(v: [f64; 4]) -> [f64; 3] {
    [v[0], v[1], v[2]]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn apply(columns: [[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|row| (0..3).map(|i| columns[i][row] * v[i]).sum())
}
fn unit(v: [f64; 3]) -> XorResult<[f64; 3]> {
    let max = v.iter().fold(0.0f64, |a, b| a.max(b.abs()));
    if max == 0.0 || !max.is_finite() {
        return Err(XorError::message("模型变换后的方向无效"));
    }
    let v = v.map(|n| n / max);
    let length = dot(v, v).sqrt();
    Ok(v.map(|n| n / length))
}
fn checked(v: [f64; 3]) -> XorResult<[f32; 3]> {
    let output = v.map(|n| n as f32);
    if !output.iter().all(|n| n.is_finite()) {
        return Err(XorError::message("模型烘焙结果超过有限f32"));
    }
    Ok(output)
}
