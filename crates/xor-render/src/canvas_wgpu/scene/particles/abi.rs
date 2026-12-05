//! 与WGSL逐字段同版；不能用Rust默认布局猜Storage或Uniform字节。
use crate::{canvas_scene::CanvasParticleEmitter, canvas_wgpu::views::FrameView};
use bytemuck::{Pod, Zeroable};
pub(super) const PARTICLE_BYTES: u64 = 64;
pub(super) const CONTROL_BYTES: u64 = 96;
pub(super) const VIEW_BYTES: u64 = 320;
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Control {
    counts: [u32; 4],
    step: [f32; 4],
    gravity: [f32; 4],
    color: [f32; 4],
    shape: [f32; 4],
    seed: [u32; 4],
}
pub(super) fn control(
    p: crate::canvas_scene::CanvasParticleParameters,
    a: &super::clock::Advance,
    previous_valid: bool,
) -> [u8; 96] {
    let c = Control {
        counts: [p.capacity, a.steps, a.first_serial, a.spawn_count],
        step: [
            super::clock::STEP as f32,
            p.lifetime,
            p.speed,
            p.spread_radians,
        ],
        gravity: [p.gravity[0], p.gravity[1], p.gravity[2], 0.0],
        color: p.color,
        shape: [p.size, p.emission_rate, p.soft_distance, 0.0],
        seed: [
            p.seed,
            a.first_serial % p.capacity,
            u32::from(previous_valid),
            0,
        ],
    };
    *bytemuck::cast_ref(&c)
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct View {
    projection: [[f32; 4]; 4],
    inverse: [[f32; 4]; 4],
    model: [[f32; 4]; 4],
    right: [f32; 4],
    up: [f32; 4],
    forward: [f32; 4],
    rect: [f32; 4],
    camera_position: [f32; 4],
    fog_color_opacity: [f32; 4],
    fog_density_height: [f32; 4],
    fog_distance: [f32; 4],
}
pub(super) fn view(
    emitter: &CanvasParticleEmitter,
    v: &FrameView,
    fog: super::super::fog::FogUniform,
) -> [u8; 320] {
    let c = v.raster_camera();
    let matrix = |m: rcmg_core::Mat4| {
        [
            m.x_axis.to_array(),
            m.y_axis.to_array(),
            m.z_axis.to_array(),
            m.w_axis.to_array(),
        ]
    };
    let (_, forward, _) = c.light_depth_camera();
    let f = rcmg_game::Vec3::new(forward[0], forward[1], forward[2]);
    let r = f.cross(c.up()).normalize_or_zero();
    let u = r.cross(f).normalize_or_zero();
    let model = crate::canvas_scene::transform::instance_transform(
        emitter.position,
        emitter.rotation_degrees,
        emitter.scale,
    );
    let eye = c.eye();
    let p = View {
        camera_position: [eye.x, eye.y, eye.z, f32::from(c.is_orthographic())],
        fog_color_opacity: fog.color_opacity,
        fog_density_height: fog.density_height,
        fog_distance: fog.distance,
        projection: matrix(c.view_projection()),
        inverse: matrix(c.inverse_view_projection()),
        model: matrix(model),
        right: [r.x, r.y, r.z, emitter.parameters.soft_distance],
        up: [u.x, u.y, u.z, 0.0],
        forward: [f.x, f.y, f.z, 0.0],
        rect: [
            v.rect.x as f32,
            v.rect.y as f32,
            v.rect.width as f32,
            v.rect.height as f32,
        ],
    };
    *bytemuck::cast_ref(&p)
}
