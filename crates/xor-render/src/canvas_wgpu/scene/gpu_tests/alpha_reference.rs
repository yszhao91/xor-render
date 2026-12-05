//! 独立f64屏幕三角插值与两纹素Repeat线性采样，不调用生产Alpha Shader。
use super::*;
use crate::production::RenderAssetSnapshot;
use rcmg_core::Mat4;

pub(super) fn fixture(mirrored_back: bool) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = super::hdr_numerics::fixture();
    let object = &mut scene.objects[0];
    object.scale = if mirrored_back {
        [-1.0, 1.0, 1.0]
    } else {
        [1.0; 3]
    };
    object.cast_shadows = true;
    object.material.inline_surface.unlit = true;
    object.material.inline_surface.double_sided = mirrored_back;
    object.material.inline_textures.base_color = Some("alpha-pattern".into());
    if let Some(camera) = &mut scene.camera {
        camera.projection = crate::canvas_scene::CanvasProjection::Orthographic {
            vertical_size: 8.0,
            near: 0.1,
            far: 10.0,
        };
    }
    assets.meshes[0].vertices = assets.meshes[0]
        .vertices
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let mut vertex = *v;
            vertex.position = vertex.position.map(|p| p * 4.0);
            vertex.uv = [[0.0, 0.5], [1.0, 0.5], [0.5, 0.5]][i];
            vertex
        })
        .collect::<Vec<_>>()
        .into();
    if mirrored_back {
        assets.meshes[0].indices = vec![0, 2, 1].into();
    }
    assets.textures[0].key = "alpha-pattern".into();
    assets.textures[0].mips[0].width = 2;
    assets.textures[0].mips[0].rgba8 = vec![255, 255, 255, 0, 255, 255, 255, 255].into();
    (scene, assets)
}
pub(super) fn alpha(index: usize, matrix: Mat4, mirrored: bool) -> Option<f64> {
    let columns = [
        matrix.x_axis.to_array(),
        matrix.y_axis.to_array(),
        matrix.z_axis.to_array(),
        matrix.w_axis.to_array(),
    ];
    let source = [
        [-3.0, -3.0, 0.0, 1.0],
        [3.0, -3.0, 0.0, 1.0],
        [0.0, 3.0, 0.0, 1.0],
    ];
    let screen: [[f64; 2]; 3] = source.map(|mut p| {
        if mirrored {
            p[0] = -p[0];
        }
        let clip: [f64; 4] =
            std::array::from_fn(|axis| (0..4).map(|c| f64::from(columns[c][axis]) * p[c]).sum());
        [clip[0] / clip[3], clip[1] / clip[3]]
    });
    let p = [
        ((index % 64) as f64 + 0.5) / 32.0 - 1.0,
        1.0 - ((index / 64) as f64 + 0.5) / 32.0,
    ];
    let area = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let total = area(screen[0], screen[1], screen[2]);
    let weights = [
        area(screen[1], screen[2], p) / total,
        area(screen[2], screen[0], p) / total,
        area(screen[0], screen[1], p) / total,
    ];
    if weights.iter().any(|w| *w < 0.03) {
        return None;
    }
    let u = weights[1] + weights[2] * 0.5;
    let texel = u * 2.0 - 0.5;
    let left = texel.floor() as i64;
    let f = texel - texel.floor();
    let a = (left.rem_euclid(2)) as f64;
    let b = ((left + 1).rem_euclid(2)) as f64;
    Some(a * (1.0 - f) + b * f)
}

pub(super) fn compare_depth(
    actual: &[u8],
    opaque: &[u8],
    matrix: Mat4,
    mirrored: bool,
    cutoff: f32,
    clear_depth: f32,
) -> usize {
    let mut tested = 0;
    for (index, (a, b)) in actual
        .as_chunks::<4>()
        .0
        .iter()
        .zip(opaque.as_chunks::<4>().0)
        .enumerate()
    {
        let Some(alpha) = alpha(index, matrix, mirrored) else {
            continue;
        };
        if (alpha - f64::from(cutoff)).abs() < 0.001 {
            continue;
        }
        let a = f32::from_le_bytes(*a);
        let b = f32::from_le_bytes(*b);
        assert!(
            a.is_finite() && b.is_finite() && b != clear_depth,
            "必须有真实不透明参考覆盖"
        );
        if alpha >= f64::from(cutoff) {
            assert_eq!(a, b, "存活片元深度: index={index} cutoff={cutoff}");
        } else {
            assert_eq!(
                a, clear_depth,
                "孔洞不能写深度: index={index} alpha={alpha} cutoff={cutoff}"
            );
        }
        tested += 1;
    }
    assert!(tested > 200, "需要覆盖足够三角内像素");
    tested
}
