//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_particle_system_creation() {
    let system = GpuParticleSystem::new(10000);
    assert_eq!(system.max_particles, 10000);
    assert_eq!(system.active_particles, 0);
}

#[test]
fn test_point_emitter() {
    let emitter = ParticleEmitter::point(Vec3::ZERO, 100.0, 2.0);
    assert_eq!(emitter.shape, EmitterShape::Point);
    assert_eq!(emitter.emission_rate, 100.0);
}

#[test]
fn test_sphere_emitter() {
    let emitter = ParticleEmitter::sphere(Vec3::ZERO, 1.0, 50.0, 3.0);
    assert_eq!(emitter.shape, EmitterShape::Sphere { radius: 1.0 });
}

#[test]
fn test_cone_emitter() {
    let emitter = ParticleEmitter::cone(Vec3::ZERO, 0.5, 0.3, 80.0, 1.5);
    assert_eq!(
        emitter.shape,
        EmitterShape::Cone {
            radius: 0.5,
            angle: 0.3
        }
    );
}

#[test]
fn test_box_emitter() {
    let size = Vec3::new(1.0, 2.0, 3.0);
    let emitter = ParticleEmitter::box_emitter(Vec3::ZERO, size, 60.0, 2.5);
    assert_eq!(emitter.shape, EmitterShape::Box { size });
}

#[test]
fn test_emitter_update() {
    let mut emitter = ParticleEmitter::point(Vec3::ZERO, 100.0, 2.0);
    let particles = emitter.update(0.1);
    assert!(particles > 0);
}

#[test]
fn test_emitter_disabled() {
    let mut emitter = ParticleEmitter::point(Vec3::ZERO, 100.0, 2.0);
    emitter.enabled = false;
    let particles = emitter.update(0.1);
    assert_eq!(particles, 0);
}

#[test]
fn test_force_field_point() {
    let field = ForceField::point(Vec3::ZERO, 10.0, 5.0);
    assert_eq!(field.field_type, ForceFieldType::Point);
    assert_eq!(field.strength, 10.0);
}

#[test]
fn test_force_field_directional() {
    let field = ForceField::directional(Vec3::X, 5.0);
    assert_eq!(field.field_type, ForceFieldType::Directional);
}

#[test]
fn test_force_field_vortex() {
    let field = ForceField::vortex(Vec3::ZERO, Vec3::Y, 8.0, 3.0);
    assert_eq!(field.field_type, ForceFieldType::Vortex);
}

#[test]
fn test_force_field_apply() {
    let field = ForceField::point(Vec3::ZERO, 10.0, 5.0);
    let force = field.apply(Vec3::new(1.0, 0.0, 0.0));
    assert!(force.length() > 0.0);
}

#[test]
fn test_simulation_creation() {
    let sim = ParticleSimulation::new();
    assert_eq!(sim.gravity, Vec3::new(0.0, -9.8, 0.0));
    assert_eq!(sim.drag, 0.1);
}

#[test]
fn test_simulation_add_force_field() {
    let mut sim = ParticleSimulation::new();
    sim.add_force_field(ForceField::point(Vec3::ZERO, 10.0, 5.0));
    assert_eq!(sim.force_fields.len(), 1);
}

#[test]
fn test_simulation_simulate() {
    let sim = ParticleSimulation::new();
    let (new_pos, _new_vel) = sim.simulate(Vec3::ZERO, Vec3::ZERO, 0.016);
    assert!(new_pos.y < 0.0); // 受重力影响下落
}

#[test]
fn test_render_config_creation() {
    let config = ParticleRenderConfig::new(0.5);
    assert_eq!(config.particle_size, 0.5);
    assert_eq!(config.color_gradient.len(), 2);
}

#[test]
fn test_render_config_get_color() {
    let config = ParticleRenderConfig::new(0.5);
    let color = config.get_color(0.5);
    assert!(color.w < 1.0); // 半透明
}

#[test]
fn test_system_add_emitter() {
    let mut system = GpuParticleSystem::new(10000);
    system.add_emitter(ParticleEmitter::point(Vec3::ZERO, 100.0, 2.0));
    assert_eq!(system.emitter_count(), 1);
}

#[test]
fn test_system_update() {
    let mut system = GpuParticleSystem::new(10000);
    system.add_emitter(ParticleEmitter::point(Vec3::ZERO, 100.0, 2.0));
    system.update(0.1);
    assert!(system.particle_count() > 0);
}

#[test]
fn test_system_max_particles() {
    let mut system = GpuParticleSystem::new(100);
    system.add_emitter(ParticleEmitter::point(Vec3::ZERO, 10000.0, 2.0));
    system.update(1.0);
    assert!(system.particle_count() <= 100);
}

#[test]
fn test_system_clear() {
    let mut system = GpuParticleSystem::new(10000);
    system.add_emitter(ParticleEmitter::point(Vec3::ZERO, 100.0, 2.0));
    system.update(0.1);
    system.clear();
    assert_eq!(system.particle_count(), 0);
    assert_eq!(system.emitter_count(), 0);
}

#[test]
fn test_fire_effect() {
    let (emitter, config) = presets::fire_effect();
    assert_eq!(emitter.emission_rate, 100.0);
    assert!(config.color_gradient.len() >= 3);
}

#[test]
fn test_smoke_effect() {
    let (emitter, config) = presets::smoke_effect();
    assert_eq!(emitter.emission_rate, 50.0);
    assert!(config.particle_size > 0.0);
}

#[test]
fn test_explosion_effect() {
    let (emitter, config) = presets::explosion_effect();
    assert_eq!(emitter.emission_rate, 500.0);
    assert!(config.color_gradient.len() >= 4);
}

#[test]
fn test_magic_effect() {
    let (_emitter, config) = presets::magic_effect();
    assert!(config.texture_animation);
    assert_eq!(config.texture_frames, 4);
}
