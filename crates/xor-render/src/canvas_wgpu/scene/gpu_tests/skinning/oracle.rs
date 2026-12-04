//! 独立解析GPU72/16字节和作者平面UV；f64参考不调用生产skinning函数。
use super::*;
fn half(bits: u16) -> f64 {
    let sign = if bits & 0x8000 == 0 { 1. } else { -1. };
    let exponent = i32::from((bits >> 10) & 31);
    let mantissa = f64::from(bits & 1023);
    if exponent == 0 {
        sign * mantissa * 2f64.powi(-24)
    } else {
        sign * (1. + mantissa / 1024.) * 2f64.powi(exponent - 15)
    }
}
pub(super) fn motion(c: &capture::Capture, dx: f64, valid: bool) {
    let mut covered = 0;
    for i in 0..(EXTENT[0] * EXTENT[1]) as usize {
        let id = c.id(i);
        if id == 0 {
            assert_eq!(c.motion(i), [0.; 4]);
            continue;
        }
        let value = c.motion(i);
        assert_eq!(value[3], 1.);
        assert_eq!(value[2], if valid { 1. } else { 0. });
        if c.lookup[id as usize] != "animated" {
            continue;
        }
        assert_eq!(value[1], 0.);
        // 正交作者vertical2/原view aspect2，dx=.125等dyadic半浮精确可表示。
        assert_eq!(value[0], if valid { dx / 4. } else { 0. });
        covered += 1;
    }
    assert!(covered > 32, "真实表面必须覆盖而非只dispatch");
}
pub(super) fn vertices(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    dx: f32,
    mirror: bool,
) {
    let observer = renderer.scene.test_skin_snapshot().unwrap();
    assert!(observer.ready());
    let mut actual = Vec::new();
    for page in 0..observer.pages() {
        let (vertex, _) = observer.vertices(page);
        let words = super::super::visibility::read_buffer(
            context.device(),
            context.queue(),
            vertex,
            0,
            vertex.size(),
        );
        let (position, _) = observer.positions(page);
        let positions = super::super::visibility::read_buffer(
            context.device(),
            context.queue(),
            position,
            0,
            position.size(),
        );
        for index in observer.dynamic_vertices(page) {
            let first = index as usize * 18;
            let point = std::array::from_fn::<_, 3, _>(|a| f32::from_bits(words[first + a]));
            assert_eq!(
                &words[first..first + 3],
                &positions[index as usize * 4..index as usize * 4 + 3]
            );
            assert_eq!(f32::from_bits(positions[index as usize * 4 + 3]), 1.);
            let n = std::array::from_fn::<_, 3, _>(|a| f32::from_bits(words[first + 3 + a]));
            assert_eq!(n, [0., 0., 1.]);
            assert_eq!(
                f32::from_bits(words[first + 17]),
                if mirror { -1. } else { 1. }
            );
            actual.push(point);
        }
    }
    for x in [-0.5, 0.5] {
        for y in [-0.5, 0.5] {
            let expected = [(if mirror { -x } else { x }) + dx, y, 0.];
            assert!(
                actual.contains(&expected),
                "第8影响或节点变形未进入真实72B顶点: {expected:?}"
            );
        }
    }
}
#[expect(
    clippy::too_many_arguments,
    reason = "独立作者资产、姿态、真实输出和样本模式共同界定严格参考，不持第二渲染状态"
)]
pub(super) fn reference(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    samples: SceneMsaaMode,
    requests: &[RenderCanvasRequest],
    delta: [f64; 2],
    mirror: bool,
    actual: &capture::Capture,
    actual_renderer: &WgpuCanvasRenderer,
    label: &str,
) {
    let mut assets = assets.clone();
    let mesh = &mut assets.meshes[0];
    mesh.animation = None;
    mesh.vertices = mesh
        .vertices
        .iter()
        .map(|vertex| {
            let mut v = *vertex;
            v.position[0] = ((if mirror {
                -f64::from(v.position[0])
            } else {
                f64::from(v.position[0])
            }) + delta[0]) as f32;
            v.position[1] = (f64::from(v.position[1]) + delta[1]) as f32;
            if mirror {
                v.tangent[0] = -v.tangent[0];
                v.tangent[3] = -v.tangent[3];
            }
            v
        })
        .collect::<Vec<_>>()
        .into();
    if mirror {
        let mut indices = mesh.indices.to_vec();
        for triangle in indices.as_chunks_mut::<3>().0 {
            triangle.swap(1, 2);
        }
        mesh.indices = indices.into();
    }
    let mut renderer = fixture::renderer(context, scene, &assets, samples, 0);
    let requests = requests
        .iter()
        .cloned()
        .map(|mut request| {
            request.auxiliary_outputs.motion_vectors = false;
            request
        })
        .collect::<Vec<_>>();
    let reference = capture::submit(
        capture::encode(&mut renderer, context, &requests).unwrap(),
        context,
        label,
    );
    assert_eq!(actual.rgba, reference.rgba);
    assert_eq!(actual.hdr, reference.hdr);
    assert_eq!(actual.raw[0], reference.raw[0]);
    assert_eq!(actual.raw[2], reference.raw[2]);
    assert_eq!(actual.lookup, reference.lookup);
    // inverse-transpose的-0与作者+0语义相同；法线所有分量数值仍逐项严格相等，不放宽误差。
    for (a, b) in actual.raw[1]
        .as_chunks::<2>()
        .0
        .iter()
        .zip(reference.raw[1].as_chunks::<2>().0)
    {
        assert_eq!(half(u16::from_le_bytes(*a)), half(u16::from_le_bytes(*b)));
    }
    if !scene.lights.is_empty() {
        let key = crate::canvas_wgpu::scene::shadow_cascades::ShadowSliceKey {
            family_slot: 0,
            cascade_index: 0,
        };
        let a = super::super::cascaded_shadows::observation::depth(
            actual_renderer,
            context,
            key,
            &format!("{label}-actual-shadow"),
            true,
        );
        let b = super::super::cascaded_shadows::observation::depth(
            &renderer,
            context,
            key,
            &format!("{label}-reference-shadow"),
            true,
        );
        assert_eq!(
            a, b,
            "同实际light P，Shadow必须读取真正变形几何，不是rest页"
        );
    }
    for index in 0..(EXTENT[0] * EXTENT[1]) as usize {
        if actual.id(index) != 0 {
            let byte = index * 8 + 4;
            assert_eq!(
                half(u16::from_le_bytes(
                    actual.raw[1][byte..byte + 2].try_into().unwrap()
                )),
                1.
            );
        }
    }
}
