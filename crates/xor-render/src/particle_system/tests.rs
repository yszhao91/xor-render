//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_particle_emitter_creation() {
    let emitter = ParticleEmitter::new(Vec3::ZERO);
    assert_eq!(emitter.position(), Vec3::ZERO);
    assert!(emitter.is_enabled());
}

#[test]
fn test_emitter_with_rate() {
    let emitter = ParticleEmitter::new(Vec3::ZERO).with_emission_rate(100.0);
    assert_eq!(emitter.emission_rate(), 100.0);
}

#[test]
fn test_particles_to_emit() {
    let emitter = ParticleEmitter::new(Vec3::ZERO).with_emission_rate(10.0);
    let count = emitter.particles_to_emit(1.0);
    assert_eq!(count, 10);
}

#[test]
fn test_emit_particle() {
    let emitter = ParticleEmitter::new(Vec3::ZERO).with_lifetime(5.0);
    let particle = emitter.emit_particle(0.5);
    assert_eq!(particle.lifetime, 5.0);
    assert_eq!(particle.age, 0.0);
}

#[test]
fn test_particle_update() {
    let mut particle = Particle {
        position: Vec3::ZERO,
        velocity: Vec3::new(1.0, 0.0, 0.0),
        lifetime: 10.0,
        age: 0.0,
        size: 1.0,
        color: Vec4::ONE,
    };

    particle.update(1.0);
    assert_eq!(particle.position, Vec3::new(1.0, 0.0, 0.0));
    assert_eq!(particle.age, 1.0);
}

#[test]
fn test_particle_is_alive() {
    let mut particle = Particle {
        position: Vec3::ZERO,
        velocity: Vec3::ZERO,
        lifetime: 5.0,
        age: 0.0,
        size: 1.0,
        color: Vec4::ONE,
    };

    assert!(particle.is_alive());
    particle.age = 6.0;
    assert!(!particle.is_alive());
}

#[test]
fn test_gravity_force() {
    let force = ParticleForce::Gravity(Vec3::new(0.0, -9.8, 0.0));
    let particle = Particle {
        position: Vec3::ZERO,
        velocity: Vec3::ZERO,
        lifetime: 10.0,
        age: 0.0,
        size: 1.0,
        color: Vec4::ONE,
    };

    let applied = force.apply(&particle);
    assert_eq!(applied, Vec3::new(0.0, -9.8, 0.0));
}

#[test]
fn test_particle_system_creation() {
    let system = ParticleSystem::new(1000);
    assert_eq!(system.max_particles(), 1000);
    assert_eq!(system.particle_count(), 0);
}

#[test]
fn test_add_emitter() {
    let mut system = ParticleSystem::new(1000);
    system.add_emitter(ParticleEmitter::new(Vec3::ZERO));
    assert_eq!(system.emitter_count(), 1);
}

#[test]
fn test_particle_system_update() {
    let mut system = ParticleSystem::new(1000);
    let emitter = ParticleEmitter::new(Vec3::ZERO).with_emission_rate(10.0);
    system.add_emitter(emitter);

    system.update(1.0);
    assert!(system.particle_count() > 0);
}

#[test]
fn test_particle_system_reset() {
    let mut system = ParticleSystem::new(1000);
    system.add_emitter(ParticleEmitter::new(Vec3::ZERO));
    system.update(1.0);

    system.reset();
    assert_eq!(system.particle_count(), 0);
}

#[test]
fn test_max_particles_limit() {
    let mut system = ParticleSystem::new(10);
    let emitter = ParticleEmitter::new(Vec3::ZERO).with_emission_rate(100.0);
    system.add_emitter(emitter);

    system.update(1.0);
    assert!(system.particle_count() <= 10);
}
