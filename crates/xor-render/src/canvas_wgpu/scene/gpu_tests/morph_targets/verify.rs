//! 独立作者静态参考走原Main/Surface/Shadow；不以计算Shader复制当黄金。
use super::*;
pub(super) fn actual(renderer: &WgpuCanvasRenderer, context: &Arc<GpuContext>, dx: f32) {
    let s = renderer.scene.test_skin_snapshot().unwrap();
    let mut points = Vec::new();
    for page in 0..s.pages() {
        let (buffer, _) = s.vertices(page);
        let words = super::super::visibility::read_buffer(
            context.device(),
            context.queue(),
            buffer,
            0,
            buffer.size(),
        );
        for index in s.dynamic_vertices(page) {
            let first = index as usize * 18;
            points.push(core::array::from_fn::<_, 3, _>(|a| {
                f32::from_bits(words[first + a])
            }));
            assert_eq!(
                core::array::from_fn::<_, 3, _>(|a| f32::from_bits(words[first + 3 + a])),
                [1., 0., 0.]
            );
            assert_eq!(
                core::array::from_fn::<_, 4, _>(|a| f32::from_bits(words[first + 14 + a])),
                [0., 1., 0., 1.]
            );
        }
    }
    for x in [-0.5, 0.5] {
        for y in [-0.5, 0.5] {
            assert!(points.contains(&[x + dx, y, 0.]));
        }
    }
}
pub(super) fn motion(c: &capture::Capture, dx: f64, valid: bool) {
    let mut covered = 0;
    for i in 0..64 * 32 {
        let id = c.id(i);
        if id == 0 {
            continue;
        }
        if c.lookup[id as usize] == "animated" {
            assert_eq!(
                c.motion(i),
                [
                    if valid { dx / 4. } else { 0. },
                    0.,
                    f64::from(u8::from(valid)),
                    1.
                ]
            );
            covered += 1;
        }
    }
    assert!(covered > 32);
}
#[expect(
    clippy::too_many_arguments,
    reason = "独立同作者参考、实际候选/样本和Shadow原路由共同界定合同"
)]
pub(super) fn reference(
    actual_renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    requests: &[RenderCanvasRequest],
    actual: &capture::Capture,
    dx: f32,
    route: u32,
) {
    let mut reference_assets = assets.clone();
    let mesh = &mut reference_assets.meshes[0];
    mesh.animation = None;
    mesh.vertices = mesh
        .vertices
        .iter()
        .map(|v| {
            let mut v = *v;
            v.position[0] += dx;
            v.normal = [1., 0., 0.];
            v.tangent = [0., 1., 0., 1.];
            v
        })
        .collect::<Vec<_>>()
        .into();
    let mut renderer = base::renderer(
        context,
        scene,
        &reference_assets,
        SceneMsaaMode::Disabled,
        0,
    );
    let mut requests = requests.to_vec();
    requests[0].auxiliary_outputs.motion_vectors = false;
    let reference = fixture::draw(
        &mut renderer,
        context,
        &requests,
        &format!("e86-static-reference-{route}"),
    );
    assert_eq!(actual.rgba, reference.rgba);
    assert_eq!(actual.hdr, reference.hdr);
    assert_eq!(actual.raw[0], reference.raw[0]);
    assert_eq!(actual.raw[2], reference.raw[2]);
    assert_eq!(actual.lookup, reference.lookup);
    // 与原E79一样，逆转置-0和作者+0数值相同；不允许任意非零误差。
    for (a, b) in actual.raw[1]
        .as_chunks::<2>()
        .0
        .iter()
        .zip(reference.raw[1].as_chunks::<2>().0)
    {
        assert_eq!(half(u16::from_le_bytes(*a)), half(u16::from_le_bytes(*b)));
    }
    if route == 4 {
        let key = crate::canvas_wgpu::scene::shadow_cascades::ShadowSliceKey {
            family_slot: 0,
            cascade_index: 0,
        };
        let a = super::super::cascaded_shadows::observation::depth(
            actual_renderer,
            context,
            key,
            "e86-shadow-actual",
            true,
        );
        let b = super::super::cascaded_shadows::observation::depth(
            &renderer,
            context,
            key,
            "e86-shadow-reference",
            true,
        );
        assert_eq!(a, b);
    }
}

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
