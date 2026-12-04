//! 独立f64广义特征值给纹理texel/局部world的最小密度，不用包围盒代替UV。
use crate::{
    canvas_wgpu::scene::mesh::{SceneBatch, SceneMesh},
    production::RenderTextureAsset,
};
use xor_asset::TextureUvTransform;
pub(super) fn batch(
    mesh: &SceneMesh,
    batch: &SceneBatch,
    uv: TextureUvTransform,
    asset: &RenderTextureAsset,
) -> (f64, [[f64; 3]; 2]) {
    let mut density = f64::INFINITY;
    let mut bounds = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    let Some(indices) = mesh
        .indices
        .get(batch.indices.start as usize..batch.indices.end as usize)
    else {
        return (0.0, bounds);
    };
    let (triangles, remainder) = indices.as_chunks::<3>();
    if !remainder.is_empty() {
        return (0.0, bounds);
    }
    for triangle in triangles {
        let [Some(a), Some(b), Some(c)] = triangle.map(|i| mesh.vertices.get(i as usize)) else {
            return (0.0, bounds);
        };
        let vertices = [a, b, c];
        let p: [[f64; 3]; 3] = std::array::from_fn(|i| vertices[i].position.map(f64::from));
        for v in p {
            for axis in 0..3 {
                bounds[0][axis] = bounds[0][axis].min(v[axis]);
                bounds[1][axis] = bounds[1][axis].max(v[axis]);
            }
        }
        let t: [[f64; 2]; 3] = std::array::from_fn(|i| {
            let original = if uv.tex_coord == 0 {
                vertices[i].uv
            } else {
                vertices[i].uv1
            };
            let [x, y] = original.map(f64::from);
            let (s, c) = f64::from(uv.rotation).sin_cos();
            let x = x * f64::from(uv.scale[0]);
            let y = y * f64::from(uv.scale[1]);
            [
                (c * x - s * y) * f64::from(asset.mips[0].width),
                (s * x + c * y) * f64::from(asset.mips[0].height),
            ]
        });
        let value = triangle_density(p, t);
        if value <= 0.0 || !value.is_finite() {
            return (0.0, bounds);
        }
        density = density.min(value);
    }
    (if density.is_finite() { density } else { 0.0 }, bounds)
}
pub(in crate::canvas_wgpu::scene::textures::streaming) fn triangle_density(
    p: [[f64; 3]; 3],
    t: [[f64; 2]; 3],
) -> f64 {
    let a: [f64; 3] = std::array::from_fn(|i| p[1][i] - p[0][i]);
    let b: [f64; 3] = std::array::from_fn(|i| p[2][i] - p[0][i]);
    let u: [f64; 2] = std::array::from_fn(|i| t[1][i] - t[0][i]);
    let v: [f64; 2] = std::array::from_fn(|i| t[2][i] - t[0][i]);
    let dot = |a: [f64; 3], b: [f64; 3]| a.into_iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let [g00, g01, g11] = [dot(a, a), dot(a, b), dot(b, b)];
    let [q00, q01, q11] = [
        u[0] * u[0] + u[1] * u[1],
        u[0] * v[0] + u[1] * v[1],
        v[0] * v[0] + v[1] * v[1],
    ];
    let detg = g00 * g11 - g01 * g01;
    let detu = u[0] * v[1] - u[1] * v[0];
    let c = detu * detu;
    let trace = q00 * g11 + q11 * g00 - 2.0 * q01 * g01;
    let discriminant = trace * trace - 4.0 * detg * c;
    if detg <= 0.0 || c <= 0.0 || trace <= 0.0 || discriminant < 0.0 {
        return 0.0;
    }
    // 避免 trace-sqrt 的相消；保守退化Full，不猜一个密度。
    (2.0 * c / (trace + discriminant.sqrt())).sqrt()
}
