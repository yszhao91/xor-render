use crate::material_type::{AlphaMode, MaterialType};

/// Texture handle (placeholder for future texture system)
pub type TextureHandle = u64;

/// Material properties for PBR rendering
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MaterialProperties {
    /// Base color (RGBA)
    pub albedo: [f32; 4],
    /// Metallic factor (0.0 = dielectric, 1.0 = metal)
    pub metallic: f32,
    /// Roughness factor (0.0 = smooth, 1.0 = rough)
    pub roughness: f32,
    /// Emissive color (RGB)
    pub emissive: [f32; 3],
    /// Albedo texture handle
    pub albedo_texture: Option<TextureHandle>,
    /// Normal map texture handle
    pub normal_texture: Option<TextureHandle>,
    /// Metallic-roughness texture handle (metallic in B, roughness in G)
    pub metallic_roughness_texture: Option<TextureHandle>,
}

impl MaterialProperties {
    /// Create default material properties (white, non-metallic, medium roughness)
    pub fn new() -> Self {
        Self {
            albedo: [1.0, 1.0, 1.0, 1.0],
            metallic: 0.0,
            roughness: 0.5,
            emissive: [0.0, 0.0, 0.0],
            albedo_texture: None,
            normal_texture: None,
            metallic_roughness_texture: None,
        }
    }

    /// Create material with custom albedo color
    pub fn with_albedo(mut self, albedo: [f32; 4]) -> Self {
        self.albedo = albedo;
        self
    }

    /// Create material with custom metallic factor
    pub fn with_metallic(mut self, metallic: f32) -> Self {
        self.metallic = metallic.clamp(0.0, 1.0);
        self
    }

    /// Create material with custom roughness factor
    pub fn with_roughness(mut self, roughness: f32) -> Self {
        self.roughness = roughness.clamp(0.0, 1.0);
        self
    }

    /// Create material with emissive color
    pub fn with_emissive(mut self, emissive: [f32; 3]) -> Self {
        self.emissive = emissive;
        self
    }
}

impl Default for MaterialProperties {
    fn default() -> Self {
        Self::new()
    }
}

/// Material definition
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Material {
    /// Material type
    pub material_type: MaterialType,
    /// Material properties
    pub properties: MaterialProperties,
    /// Whether the material is double-sided
    pub double_sided: bool,
    /// Alpha blending mode
    pub alpha_mode: AlphaMode,
}

impl Material {
    /// Create a new standard PBR material
    pub fn new() -> Self {
        Self {
            material_type: MaterialType::Standard,
            properties: MaterialProperties::new(),
            double_sided: false,
            alpha_mode: AlphaMode::Opaque,
        }
    }

    /// Create an unlit material
    pub fn unlit() -> Self {
        Self {
            material_type: MaterialType::Unlit,
            properties: MaterialProperties::new(),
            double_sided: false,
            alpha_mode: AlphaMode::Opaque,
        }
    }

    /// Set material type
    pub fn with_type(mut self, material_type: MaterialType) -> Self {
        self.material_type = material_type;
        self
    }

    /// Set material properties
    pub fn with_properties(mut self, properties: MaterialProperties) -> Self {
        self.properties = properties;
        self
    }

    /// Set double-sided rendering
    pub fn with_double_sided(mut self, double_sided: bool) -> Self {
        self.double_sided = double_sided;
        self
    }

    /// Set alpha mode
    pub fn with_alpha_mode(mut self, alpha_mode: AlphaMode) -> Self {
        self.alpha_mode = alpha_mode;
        self
    }
}

impl Default for Material {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_material_properties_default() {
        let props = MaterialProperties::new();
        assert_eq!(props.albedo, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(props.metallic, 0.0);
        assert_eq!(props.roughness, 0.5);
        assert_eq!(props.emissive, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn test_material_properties_builder() {
        let props = MaterialProperties::new()
            .with_albedo([1.0, 0.0, 0.0, 1.0])
            .with_metallic(0.8)
            .with_roughness(0.2)
            .with_emissive([0.5, 0.5, 0.5]);

        assert_eq!(props.albedo, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(props.metallic, 0.8);
        assert_eq!(props.roughness, 0.2);
        assert_eq!(props.emissive, [0.5, 0.5, 0.5]);
    }

    #[test]
    fn test_material_default() {
        let material = Material::new();
        assert_eq!(material.material_type, MaterialType::Standard);
        assert!(!material.double_sided);
        assert_eq!(material.alpha_mode, AlphaMode::Opaque);
    }

    #[test]
    fn test_material_unlit() {
        let material = Material::unlit();
        assert_eq!(material.material_type, MaterialType::Unlit);
    }

    #[test]
    fn test_material_builder() {
        let material = Material::new()
            .with_type(MaterialType::Unlit)
            .with_double_sided(true)
            .with_alpha_mode(AlphaMode::Blend);

        assert_eq!(material.material_type, MaterialType::Unlit);
        assert!(material.double_sided);
        assert_eq!(material.alpha_mode, AlphaMode::Blend);
    }

    #[test]
    fn test_metallic_clamping() {
        let props = MaterialProperties::new().with_metallic(1.5);
        assert_eq!(props.metallic, 1.0);

        let props = MaterialProperties::new().with_metallic(-0.5);
        assert_eq!(props.metallic, 0.0);
    }

    #[test]
    fn test_roughness_clamping() {
        let props = MaterialProperties::new().with_roughness(1.5);
        assert_eq!(props.roughness, 1.0);

        let props = MaterialProperties::new().with_roughness(-0.5);
        assert_eq!(props.roughness, 0.0);
    }
}
