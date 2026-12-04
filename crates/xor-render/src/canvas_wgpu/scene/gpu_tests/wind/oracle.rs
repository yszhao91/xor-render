//! 实际覆盖/原件先保存；独立闭式正交运动及f64逆转置，不读取Shader结果造golden。
use super::*;
fn half(bits: u16) -> f64 {
    let sign = if bits & 0x8000 == 0 { 1. } else { -1. };
    let e = (bits >> 10) & 31;
    let f = bits & 1023;
    sign * if e == 0 {
        f64::from(f) * 2_f64.powi(-24)
    } else {
        (1. + f64::from(f) / 1024.) * 2_f64.powi(i32::from(e) - 15)
    }
}
/// 允许规范half相邻两量化值，并独立64eps的f32计算界；不反推/放松驱动输出。
pub(super) fn quantized(actual: f64, expected: f64) {
    let bound = 64. * f64::from(f32::EPSILON) * expected.abs().max(1.);
    let abs = expected.abs();
    let mut below = 0.;
    let mut above = 65504.;
    // 分别求整个f32界两端包围的half格点；RNE与RTZ均处于此有据区间。
    let lo = (abs - bound).max(0.);
    let hi = abs + bound;
    for bits in 0..=0x7bffu16 {
        let v = half(bits);
        if v <= lo {
            below = v;
        }
        if v >= hi {
            above = v;
            break;
        }
    }
    assert!(actual.signum() == expected.signum() || actual == 0. || expected == 0.);
    assert!(
        actual.abs() >= below && actual.abs() <= above,
        "actual={actual} expected={expected} interval=[{below},{above}]"
    );
}
pub(super) fn motion(c: &capture::Capture, dx: f64, valid: bool) {
    let mut covered = 0;
    let mut background = 0;
    for i in 0..(EXTENT[0] * EXTENT[1]) as usize {
        let m = c.motion(i);
        if c.id(i) == 0 {
            assert_eq!(m, [0.; 4]);
            background += 1;
            continue;
        }
        assert_eq!(m[3], 1.);
        assert_eq!(m[2], f64::from(u8::from(valid)));
        if valid {
            quantized(m[0], dx / 5.6);
            assert_eq!(m[1], 0.);
        } else {
            assert_eq!(m[..2], [0.; 2]);
        }
        covered += 1;
    }
    assert!(covered > 128 && background > 128);
}
pub(super) fn routes(r: &WgpuCanvasRenderer, c: &Arc<GpuContext>, route: u32, label: &str) {
    let surface = r
        .diagnostics()
        .cpu_pass_timings
        .iter()
        .find(|p| p.pass == ProductionPass::ScreenSurface)
        .unwrap();
    if route > 0 {
        assert!(surface.work.indirect_indexed_draw_calls > 0);
    }
    if route == 2 {
        assert!(r.diagnostics().capabilities.gpu_spatial_visibility);
    }
    if route >= 2 && c.indexed_indirect_count_support().max_count().is_some() {
        assert!(surface.work.multi_draw_indexed_indirect_count_calls > 0);
    }
    if route == 3 {
        assert!(r.scene.lod_active_views[0]);
        let lod = r.scene.lod.as_ref().unwrap();
        let (buffer, _, count) = lod.temporal_selected();
        let words =
            super::super::visibility::read_buffer(c.device(), c.queue(), buffer, 0, buffer.size());
        let front = r
            .scene
            .mesh
            .instance_objects
            .iter()
            .position(|id| id.as_deref() == Some("front-original"))
            .unwrap();
        assert!(front < (count as usize));
        assert_eq!(words[front], 1, "Mask必须实际获准粗层而非仅开启LOD开关");
    }
    super::super::image::save(
        &format!("{label}-route"),
        "json",
        &serde_json::to_vec_pretty(r.diagnostics()).unwrap(),
    );
}
pub(super) fn jacobian(c: &Arc<GpuContext>) {
    let (mut s, mut a) = fixture::scene();
    s.objects.truncate(1);
    s.objects[0].material.inline_surface.unlit = true;
    s.objects[0].material.inline_textures.normal = None;
    s.objects[0].material.inline_textures.metallic_roughness = None;
    s.objects[0].wind = Some(CanvasWindParameters {
        direction: [0., 1.],
        root_height: -2.,
        bend_height: 4.,
        ..fixture::parameters()
    });
    let q = fixture::requests(&s, true);
    let mut r = fixture::renderer(c, &s, &a, SceneMsaaMode::Disabled, 0);
    let _first = fixture::draw(&mut r, c, &q, "e96-jacobian-first");
    r.set_simulation_time_seconds(0.25).unwrap();
    let result = fixture::draw(&mut r, c, &q, "e96-jacobian-quarter");
    let g = 9_f64 / 128.;
    let length = (1. + g * g).sqrt();
    let expected = [0., -g / length, 1. / length];
    let mut count = 0;
    for i in 0..(EXTENT[0] * EXTENT[1]) as usize {
        if result.id(i) == 0 {
            continue;
        }
        for (axis, n) in expected.into_iter().enumerate() {
            let o = i * 8 + axis * 2;
            quantized(
                half(u16::from_le_bytes(
                    result.raw[1][o..o + 2].try_into().unwrap(),
                )),
                n,
            );
        }
        count += 1;
    }
    assert!(count > 64);
    // 同物理源的独立烘焙位置参照，形状/depth/ID保持严格；法线以上述逆转置单独核。
    for m in &mut a.meshes {
        let v = m
            .vertices
            .iter()
            .map(|v| {
                let mut v = *v;
                let u = (f64::from(v.position[1]) + 2.) / 4.;
                v.position[2] = (0.25 * u * u * (3. - 2. * u)) as f32;
                v.normal = expected.map(|n| n as f32);
                v
            })
            .collect::<Vec<_>>();
        m.vertices = v.into();
    }
    s.objects[0].wind = None;
    let mut refq = q;
    refq[0].auxiliary_outputs.motion_vectors = false;
    let mut reference = fixture::renderer(c, &s, &a, SceneMsaaMode::Disabled, 0);
    let reference = fixture::draw(&mut reference, c, &refq, "e96-jacobian-reference");
    assert_eq!(result.rgba, reference.rgba);
    assert_eq!(result.hdr, reference.hdr);
    assert_eq!(result.raw[0], reference.raw[0]);
    assert_eq!(result.raw[2], reference.raw[2]);
}
