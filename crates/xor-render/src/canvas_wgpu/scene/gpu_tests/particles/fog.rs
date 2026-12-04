//! 原CS生成、真实加法粒子HDR与320B收费；只乘T，不每sprite增加散射色。
use super::*;
#[test]
#[ignore = "真实GPU：解析雾粒子同kernel透过率、原压紧/Reactive及真实512B动态stride"]
fn analytic_height_fog_actual_particles_transmittance_and_view_lease() {
    let context = super::super::shared_surface::fixture::context(false);
    let mut old = fixture::renderer(&context, SceneMsaaMode::Disabled);
    let plain = fixture::encode(&mut old, &context, 0.);
    let mut fogged = fixture::renderer(&context, SceneMsaaMode::Disabled);
    let mut source = fixture::scene();
    source.environment.fog = Some(crate::canvas_scene::CanvasHeightFog {
        color_linear: [16., 8., 4.],
        attenuation_distance_m: 4.,
        height_falloff_per_m: 0.,
        ..Default::default()
    });
    fogged.set_scene(&source);
    let actual = fixture::encode(&mut fogged, &context, 0.);
    let buffers = fogged.scene.particles.test_current_buffers().unwrap();
    let alignment = u64::from(
        context
            .device()
            .limits()
            .min_uniform_buffer_offset_alignment,
    );
    let stride = 320_u64.div_ceil(alignment) * alignment;
    assert_eq!(buffers[5].1.bytes(), 16 * stride);
    assert_eq!(
        fogged.scene.graph.particle_layout().emitters[0].view_stride,
        stride
    );
    context.submit_frame(plain.frame.finish()).unwrap();
    context.submit_frame(actual.frame.finish()).unwrap();
    let read = |texture: &wgpu::Texture, bpp| {
        super::super::target_budget::support::read(texture, bpp, context.device(), context.queue())
    };
    let before = read(&plain.hdr, 8);
    let after = read(&actual.hdr, 8);
    assert_eq!(read(&plain.reactive, 1), read(&actual.reactive, 1));
    let t = (-1_f64).exp();
    let mut drawn = 0;
    for p in 0..64 * 64 {
        for axis in 0..3 {
            let value = |bytes: &[u8]| {
                let i = p * 8 + axis * 2;
                f64::from(
                    half::f16::from_bits(u16::from_le_bytes(bytes[i..i + 2].try_into().unwrap()))
                        .to_f32(),
                )
            };
            let old = value(&before);
            let expected = old * t;
            let actual = value(&after);
            if old > 0. {
                drawn += 1;
            }
            assert!(
                (actual - expected).abs() <= old.abs() * 2_f64.powi(-9) + 2_f64.powi(-22),
                "particle p={p} channel={axis} actual={actual} oracle={expected}"
            );
        }
    }
    assert!(drawn > 48, "不能用零粒子或黑图证明透过率");
    super::super::image::save("analytic-fog-particle-none", "rgba16f", &before);
    super::super::image::save("analytic-fog-particle-enabled", "rgba16f", &after);
}
