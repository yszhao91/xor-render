use rcmg_game::{Vec3, Vec4};
use std::collections::HashMap;

/// 粒子系统预设
#[derive(Debug, Clone)]
pub struct ParticlePreset {
    pub name: String,
    pub emitter: ParticleEmitter,
    pub force_fields: Vec<ForceField>,
    pub size_curve: ParticlePropertyCurve,
    pub color_curve: Vec<(f32, Vec4)>,
}

impl ParticlePreset {
    pub fn fire() -> Self {
        let mut emitter = ParticleEmitter::new(Vec3::ZERO)
            .with_shape(EmitterShape::Circle { radius: 0.5 })
            .with_emission_rate(50.0)
            .with_lifetime(2.0);
        emitter.initial_velocity = Vec3::new(0.0, 2.0, 0.0);

        let mut size_curve = ParticlePropertyCurve::new();
        size_curve.add_keyframe(0.0, 0.5);
        size_curve.add_keyframe(0.5, 1.0);
        size_curve.add_keyframe(1.0, 0.2);

        Self {
            name: "Fire".to_string(),
            emitter,
            force_fields: vec![],
            size_curve,
            color_curve: vec![
                (0.0, Vec4::new(1.0, 1.0, 0.0, 1.0)),
                (0.5, Vec4::new(1.0, 0.5, 0.0, 0.8)),
                (1.0, Vec4::new(0.5, 0.0, 0.0, 0.0)),
            ],
        }
    }

    pub fn smoke() -> Self {
        let mut emitter = ParticleEmitter::new(Vec3::ZERO)
            .with_shape(EmitterShape::Point)
            .with_emission_rate(20.0)
            .with_lifetime(5.0);
        emitter.initial_velocity = Vec3::new(0.0, 1.0, 0.0);
        emitter.velocity_randomness = 0.5;

        let mut size_curve = ParticlePropertyCurve::new();
        size_curve.add_keyframe(0.0, 0.5);
        size_curve.add_keyframe(1.0, 2.0);

        Self {
            name: "Smoke".to_string(),
            emitter,
            force_fields: vec![ForceField::new(
                Vec3::ZERO,
                ForceFieldType::Wind {
                    direction: Vec3::new(1.0, 0.0, 0.0),
                    strength: 0.5,
                },
            )],
            size_curve,
            color_curve: vec![
                (0.0, Vec4::new(0.3, 0.3, 0.3, 0.8)),
                (1.0, Vec4::new(0.5, 0.5, 0.5, 0.0)),
            ],
        }
    }

    pub fn explosion() -> Self {
        let mut emitter = ParticleEmitter::new(Vec3::ZERO)
            .with_shape(EmitterShape::Sphere { radius: 0.1 })
            .with_emission_rate(100.0)
            .with_lifetime(1.0);
        emitter.initial_velocity = Vec3::new(0.0, 5.0, 0.0);
        emitter.velocity_randomness = 3.0;

        let mut size_curve = ParticlePropertyCurve::new();
        size_curve.add_keyframe(0.0, 1.0);
        size_curve.add_keyframe(1.0, 0.0);

        Self {
            name: "Explosion".to_string(),
            emitter,
            force_fields: vec![ForceField::new(
                Vec3::ZERO,
                ForceFieldType::Gravity { strength: 9.8 },
            )],
            size_curve,
            color_curve: vec![
                (0.0, Vec4::new(1.0, 1.0, 1.0, 1.0)),
                (0.3, Vec4::new(1.0, 0.5, 0.0, 0.8)),
                (1.0, Vec4::new(0.2, 0.2, 0.2, 0.0)),
            ],
        }
    }
}

/// 粒子编辑器
pub struct ParticleEditor {
    emitters: Vec<ParticleEmitter>,
    force_fields: Vec<ForceField>,
    particles: Vec<Particle>,
    presets: HashMap<String, ParticlePreset>,
    is_playing: bool,
    time: f32,
}

impl Default for ParticleEditor {
    fn default() -> Self {
        Self::new()
    }
}

impl ParticleEditor {
    pub fn new() -> Self {
        let mut presets = HashMap::new();
        presets.insert("Fire".to_string(), ParticlePreset::fire());
        presets.insert("Smoke".to_string(), ParticlePreset::smoke());
        presets.insert("Explosion".to_string(), ParticlePreset::explosion());

        Self {
            emitters: Vec::new(),
            force_fields: Vec::new(),
            particles: Vec::new(),
            presets,
            is_playing: false,
            time: 0.0,
        }
    }

    pub fn add_emitter(&mut self, emitter: ParticleEmitter) {
        self.emitters.push(emitter);
    }

    pub fn add_force_field(&mut self, field: ForceField) {
        self.force_fields.push(field);
    }

    pub fn load_preset(&mut self, name: &str) {
        if let Some(preset) = self.presets.get(name) {
            self.emitters.clear();
            self.force_fields.clear();
            self.emitters.push(preset.emitter.clone());
            self.force_fields = preset.force_fields.clone();
        }
    }

    pub fn play(&mut self) {
        self.is_playing = true;
    }

    pub fn pause(&mut self) {
        self.is_playing = false;
    }

    pub fn reset(&mut self) {
        self.particles.clear();
        self.time = 0.0;
        self.is_playing = false;
    }

    pub fn update(&mut self, dt: f32) {
        if !self.is_playing {
            return;
        }

        self.time += dt;

        // Emit new particles
        for emitter in &self.emitters {
            let count = (emitter.emission_rate * dt) as usize;
            let new_particles = emitter.emit(count);
            self.particles.extend(new_particles);
        }

        // Update particles
        for particle in &mut self.particles {
            particle.update(dt);

            // Apply force fields
            for field in &self.force_fields {
                field.apply(particle, dt);
            }
        }

        // Remove dead particles
        self.particles.retain(|p| p.is_alive());
    }

    pub fn get_particles(&self) -> &[Particle] {
        &self.particles
    }

    pub fn particle_count(&self) -> usize {
        self.particles.len()
    }

    pub fn is_playing(&self) -> bool {
        self.is_playing
    }

    pub fn get_time(&self) -> f32 {
        self.time
    }
}

#[cfg(test)]
mod tests;

#[path = "particle_editor/emission.rs"]
mod emission;
pub use emission::EmitterShape;
pub use emission::Particle;
pub use emission::ParticleEmitter;
#[path = "particle_editor/forces.rs"]
mod forces;
pub use forces::ForceField;
pub use forces::ForceFieldType;
pub use forces::ParticlePropertyCurve;
