/// Material presets for common PBR materials
///
/// Provides pre-configured materials for metals, dielectrics, and other
/// common surface types based on real-world measured values.
use crate::pbr_material::PbrMaterial;

/// Metal material presets
pub struct MetalPresets;

impl MetalPresets {
    /// Gold material (Au)
    /// Albedo: [1.0, 0.766, 0.336]
    pub fn gold() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(1.0, 0.766, 0.336, 1.0)
            .with_metallic(1.0)
            .with_roughness(0.2)
    }

    /// Silver material (Ag)
    /// Albedo: [0.972, 0.960, 0.915]
    pub fn silver() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(0.972, 0.960, 0.915, 1.0)
            .with_metallic(1.0)
            .with_roughness(0.15)
    }

    /// Copper material (Cu)
    /// Albedo: [0.955, 0.637, 0.538]
    pub fn copper() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(0.955, 0.637, 0.538, 1.0)
            .with_metallic(1.0)
            .with_roughness(0.25)
    }

    /// Iron material (Fe)
    /// Albedo: [0.560, 0.570, 0.580]
    pub fn iron() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(0.560, 0.570, 0.580, 1.0)
            .with_metallic(1.0)
            .with_roughness(0.4)
    }

    /// Aluminum material (Al)
    /// Albedo: [0.913, 0.921, 0.925]
    pub fn aluminum() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(0.913, 0.921, 0.925, 1.0)
            .with_metallic(1.0)
            .with_roughness(0.3)
    }

    /// Titanium material (Ti)
    /// Albedo: [0.542, 0.497, 0.449]
    pub fn titanium() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(0.542, 0.497, 0.449, 1.0)
            .with_metallic(1.0)
            .with_roughness(0.35)
    }

    /// Chrome material (polished)
    /// Albedo: [0.550, 0.556, 0.554]
    pub fn chrome() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(0.550, 0.556, 0.554, 1.0)
            .with_metallic(1.0)
            .with_roughness(0.05)
    }

    /// Brass material (Cu-Zn alloy)
    /// Albedo: [0.913, 0.721, 0.431]
    pub fn brass() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(0.913, 0.721, 0.431, 1.0)
            .with_metallic(1.0)
            .with_roughness(0.3)
    }
}

/// Dielectric (non-metal) material presets
pub struct DielectricPresets;

impl DielectricPresets {
    /// Plastic material (smooth)
    pub fn plastic() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(0.8, 0.8, 0.8, 1.0)
            .with_metallic(0.0)
            .with_roughness(0.3)
    }

    /// Rubber material
    pub fn rubber() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(0.2, 0.2, 0.2, 1.0)
            .with_metallic(0.0)
            .with_roughness(0.9)
    }

    /// Wood material (generic)
    pub fn wood() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(0.6, 0.4, 0.2, 1.0)
            .with_metallic(0.0)
            .with_roughness(0.7)
    }

    /// Stone material (generic)
    pub fn stone() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(0.5, 0.5, 0.5, 1.0)
            .with_metallic(0.0)
            .with_roughness(0.8)
    }

    /// Concrete material
    pub fn concrete() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(0.6, 0.6, 0.6, 1.0)
            .with_metallic(0.0)
            .with_roughness(0.85)
    }

    /// Ceramic material (glazed)
    pub fn ceramic() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(0.9, 0.9, 0.9, 1.0)
            .with_metallic(0.0)
            .with_roughness(0.1)
    }

    /// Leather material
    pub fn leather() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(0.4, 0.3, 0.2, 1.0)
            .with_metallic(0.0)
            .with_roughness(0.6)
    }

    /// Fabric material (cloth)
    pub fn fabric() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(0.7, 0.7, 0.7, 1.0)
            .with_metallic(0.0)
            .with_roughness(0.95)
    }
}

/// Special material presets
pub struct SpecialPresets;

impl SpecialPresets {
    /// Glass material (transparent)
    pub fn glass() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(1.0, 1.0, 1.0, 0.1)
            .with_metallic(0.0)
            .with_roughness(0.0)
    }

    /// Water material (transparent)
    pub fn water() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(0.2, 0.4, 0.6, 0.5)
            .with_metallic(0.0)
            .with_roughness(0.05)
    }

    /// Ice material (semi-transparent)
    pub fn ice() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(0.8, 0.9, 1.0, 0.7)
            .with_metallic(0.0)
            .with_roughness(0.1)
    }

    /// Skin material (subsurface scattering approximation)
    pub fn skin() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(0.9, 0.7, 0.6, 1.0)
            .with_metallic(0.0)
            .with_roughness(0.4)
    }

    /// Emissive material (glowing)
    pub fn emissive(color: [f32; 3], strength: f32) -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(color[0], color[1], color[2], 1.0)
            .with_metallic(0.0)
            .with_roughness(1.0)
            .with_emissive(color[0], color[1], color[2], strength)
    }

    /// Mirror material (perfect reflection)
    pub fn mirror() -> PbrMaterial {
        PbrMaterial::new()
            .with_albedo(1.0, 1.0, 1.0, 1.0)
            .with_metallic(1.0)
            .with_roughness(0.0)
    }
}

#[cfg(test)]
mod tests;
