/// PBR (Physically Based Rendering) material system
///
/// Implements standard metallic-roughness PBR workflow with support for:
/// - Albedo (base color)
/// - Metallic and roughness parameters
/// - Normal mapping
/// - Ambient occlusion
/// - Emissive lighting
/// - Image-based lighting (IBL)
use serde::{Deserialize, Serialize};

/// Handle to a texture resource
pub type TextureHandle = u64;

/// PBR material parameters following metallic-roughness workflow
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PbrMaterial {
    /// Base color (albedo) with alpha channel [R, G, B, A]
    pub albedo: [f32; 4],

    /// Metallic factor [0.0 = dielectric, 1.0 = metal]
    pub metallic: f32,

    /// Roughness factor [0.0 = smooth, 1.0 = rough]
    pub roughness: f32,

    /// Ambient occlusion factor [0.0 = fully occluded, 1.0 = no occlusion]
    pub ao: f32,

    /// Emissive color [R, G, B]
    pub emissive: [f32; 3],

    /// Emissive strength multiplier
    pub emissive_strength: f32,

    /// Optional albedo texture map
    pub albedo_map: Option<TextureHandle>,

    /// Optional normal map (tangent space)
    pub normal_map: Option<TextureHandle>,

    /// Optional metallic-roughness map (R=unused, G=roughness, B=metallic)
    pub metallic_roughness_map: Option<TextureHandle>,

    /// Optional ambient occlusion map
    pub ao_map: Option<TextureHandle>,

    /// Optional emissive map
    pub emissive_map: Option<TextureHandle>,
}

impl PbrMaterial {
    /// Create a new PBR material with default parameters
    pub fn new() -> Self {
        Self {
            albedo: [1.0, 1.0, 1.0, 1.0],
            metallic: 0.0,
            roughness: 0.5,
            ao: 1.0,
            emissive: [0.0, 0.0, 0.0],
            emissive_strength: 1.0,
            albedo_map: None,
            normal_map: None,
            metallic_roughness_map: None,
            ao_map: None,
            emissive_map: None,
        }
    }

    /// Set albedo color
    pub fn with_albedo(mut self, r: f32, g: f32, b: f32, a: f32) -> Self {
        self.albedo = [r, g, b, a];
        self
    }

    /// Set metallic factor
    pub fn with_metallic(mut self, metallic: f32) -> Self {
        self.metallic = metallic.clamp(0.0, 1.0);
        self
    }

    /// Set roughness factor
    pub fn with_roughness(mut self, roughness: f32) -> Self {
        self.roughness = roughness.clamp(0.0, 1.0);
        self
    }

    /// Set ambient occlusion factor
    pub fn with_ao(mut self, ao: f32) -> Self {
        self.ao = ao.clamp(0.0, 1.0);
        self
    }

    /// Set emissive color and strength
    pub fn with_emissive(mut self, r: f32, g: f32, b: f32, strength: f32) -> Self {
        self.emissive = [r, g, b];
        self.emissive_strength = strength;
        self
    }

    /// Set albedo texture map
    pub fn with_albedo_map(mut self, handle: TextureHandle) -> Self {
        self.albedo_map = Some(handle);
        self
    }

    /// Set normal map
    pub fn with_normal_map(mut self, handle: TextureHandle) -> Self {
        self.normal_map = Some(handle);
        self
    }

    /// Set metallic-roughness map
    pub fn with_metallic_roughness_map(mut self, handle: TextureHandle) -> Self {
        self.metallic_roughness_map = Some(handle);
        self
    }

    /// Set ambient occlusion map
    pub fn with_ao_map(mut self, handle: TextureHandle) -> Self {
        self.ao_map = Some(handle);
        self
    }

    /// Set emissive map
    pub fn with_emissive_map(mut self, handle: TextureHandle) -> Self {
        self.emissive_map = Some(handle);
        self
    }

    /// Check if material is fully opaque
    pub fn is_opaque(&self) -> bool {
        self.albedo[3] >= 1.0
    }

    /// Check if material has any texture maps
    pub fn has_textures(&self) -> bool {
        self.albedo_map.is_some()
            || self.normal_map.is_some()
            || self.metallic_roughness_map.is_some()
            || self.ao_map.is_some()
            || self.emissive_map.is_some()
    }

    /// Check if material is emissive
    pub fn is_emissive(&self) -> bool {
        self.emissive_strength > 0.0
            && (self.emissive[0] > 0.0 || self.emissive[1] > 0.0 || self.emissive[2] > 0.0)
    }
}

impl Default for PbrMaterial {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pbr_material_default() {
        let mat = PbrMaterial::new();
        assert_eq!(mat.albedo, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(mat.metallic, 0.0);
        assert_eq!(mat.roughness, 0.5);
        assert_eq!(mat.ao, 1.0);
        assert!(mat.is_opaque());
        assert!(!mat.has_textures());
        assert!(!mat.is_emissive());
    }

    #[test]
    fn test_pbr_material_builder() {
        let mat = PbrMaterial::new()
            .with_albedo(0.8, 0.2, 0.2, 1.0)
            .with_metallic(1.0)
            .with_roughness(0.3);

        assert_eq!(mat.albedo, [0.8, 0.2, 0.2, 1.0]);
        assert_eq!(mat.metallic, 1.0);
        assert_eq!(mat.roughness, 0.3);
    }

    #[test]
    fn test_pbr_material_clamping() {
        let mat = PbrMaterial::new()
            .with_metallic(1.5)
            .with_roughness(-0.5)
            .with_ao(2.0);

        assert_eq!(mat.metallic, 1.0);
        assert_eq!(mat.roughness, 0.0);
        assert_eq!(mat.ao, 1.0);
    }

    #[test]
    fn test_pbr_material_emissive() {
        let mat = PbrMaterial::new().with_emissive(1.0, 0.5, 0.0, 2.0);

        assert_eq!(mat.emissive, [1.0, 0.5, 0.0]);
        assert_eq!(mat.emissive_strength, 2.0);
        assert!(mat.is_emissive());
    }

    #[test]
    fn test_pbr_material_textures() {
        let mat = PbrMaterial::new().with_albedo_map(1).with_normal_map(2);

        assert_eq!(mat.albedo_map, Some(1));
        assert_eq!(mat.normal_map, Some(2));
        assert!(mat.has_textures());
    }

    #[test]
    fn test_pbr_material_opacity() {
        let opaque = PbrMaterial::new().with_albedo(1.0, 1.0, 1.0, 1.0);
        let transparent = PbrMaterial::new().with_albedo(1.0, 1.0, 1.0, 0.5);

        assert!(opaque.is_opaque());
        assert!(!transparent.is_opaque());
    }
}
