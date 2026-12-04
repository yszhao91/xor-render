//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_emitter_creation() {
    let emitter = ParticleEmitter::new(Vec3::ZERO);
    assert_eq!(emitter.position, Vec3::ZERO);
    assert_eq!(emitter.emission_rate, 10.0);
}

#[test]
fn test_emitter_with_shape() {
    let emitter = ParticleEmitter::new(Vec3::ZERO).with_shape(EmitterShape::Sphere { radius: 5.0 });
    assert_eq!(emitter.shape, EmitterShape::Sphere { radius: 5.0 });
}

#[test]
fn test_emitter_emit() {
    let emitter = ParticleEmitter::new(Vec3::ZERO);
    let particles = emitter.emit(10);
    assert_eq!(particles.len(), 10);
}

#[test]
fn test_particle_update() {
    let mut particle = Particle {
        position: Vec3::ZERO,
        velocity: Vec3::new(1.0, 0.0, 0.0),
        lifetime: 2.0,
        age: 0.0,
        size: 1.0,
        color: Vec4::ONE,
        rotation: 0.0,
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
        lifetime: 2.0,
        age: 0.0,
        size: 1.0,
        color: Vec4::ONE,
        rotation: 0.0,
    };

    assert!(particle.is_alive());
    particle.age = 3.0;
    assert!(!particle.is_alive());
}

#[test]
fn test_force_field_gravity() {
    let field = ForceField::new(Vec3::ZERO, ForceFieldType::Gravity { strength: 9.8 });
    let mut particle = Particle {
        position: Vec3::new(0.0, 5.0, 0.0),
        velocity: Vec3::ZERO,
        lifetime: 2.0,
        age: 0.0,
        size: 1.0,
        color: Vec4::ONE,
        rotation: 0.0,
    };

    field.apply(&mut particle, 0.1);
    assert!(particle.velocity.y < 0.0);
}

#[test]
fn test_force_field_wind() {
    let field = ForceField::new(
        Vec3::ZERO,
        ForceFieldType::Wind {
            direction: Vec3::new(1.0, 0.0, 0.0),
            strength: 1.0,
        },
    );
    let mut particle = Particle {
        position: Vec3::new(0.0, 0.0, 0.0),
        velocity: Vec3::ZERO,
        lifetime: 2.0,
        age: 0.0,
        size: 1.0,
        color: Vec4::ONE,
        rotation: 0.0,
    };

    field.apply(&mut particle, 0.1);
    assert!(particle.velocity.x > 0.0);
}

#[test]
fn test_property_curve() {
    let mut curve = ParticlePropertyCurve::new();
    curve.add_keyframe(0.0, 0.0);
    curve.add_keyframe(1.0, 1.0);

    assert_eq!(curve.evaluate(0.0), 0.0);
    assert_eq!(curve.evaluate(0.5), 0.5);
    assert_eq!(curve.evaluate(1.0), 1.0);
}

#[test]
fn test_preset_fire() {
    let preset = ParticlePreset::fire();
    assert_eq!(preset.name, "Fire");
    assert_eq!(preset.emitter.emission_rate, 50.0);
}

#[test]
fn test_preset_smoke() {
    let preset = ParticlePreset::smoke();
    assert_eq!(preset.name, "Smoke");
    assert_eq!(preset.force_fields.len(), 1);
}

#[test]
fn test_preset_explosion() {
    let preset = ParticlePreset::explosion();
    assert_eq!(preset.name, "Explosion");
    assert_eq!(preset.emitter.emission_rate, 100.0);
}

#[test]
fn test_particle_editor_creation() {
    let editor = ParticleEditor::new();
    assert_eq!(editor.particle_count(), 0);
    assert!(!editor.is_playing());
}

#[test]
fn test_particle_editor_add_emitter() {
    let mut editor = ParticleEditor::new();
    let emitter = ParticleEmitter::new(Vec3::ZERO);
    editor.add_emitter(emitter);
    assert_eq!(editor.emitters.len(), 1);
}

#[test]
fn test_particle_editor_load_preset() {
    let mut editor = ParticleEditor::new();
    editor.load_preset("Fire");
    assert_eq!(editor.emitters.len(), 1);
}

#[test]
fn test_particle_editor_play_pause() {
    let mut editor = ParticleEditor::new();
    editor.play();
    assert!(editor.is_playing());
    editor.pause();
    assert!(!editor.is_playing());
}

#[test]
fn test_particle_editor_update() {
    let mut editor = ParticleEditor::new();
    let emitter = ParticleEmitter::new(Vec3::ZERO).with_emission_rate(10.0);
    editor.add_emitter(emitter);
    editor.play();

    editor.update(1.0);
    assert!(editor.particle_count() > 0);
}

#[test]
fn test_particle_editor_reset() {
    let mut editor = ParticleEditor::new();
    let emitter = ParticleEmitter::new(Vec3::ZERO);
    editor.add_emitter(emitter);
    editor.play();
    editor.update(1.0);

    editor.reset();
    assert_eq!(editor.particle_count(), 0);
    assert_eq!(editor.get_time(), 0.0);
    assert!(!editor.is_playing());
}
