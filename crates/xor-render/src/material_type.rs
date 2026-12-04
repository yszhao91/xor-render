/// Alpha blending mode
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum AlphaMode {
    /// Fully opaque
    #[default]
    Opaque,
    /// Alpha testing with cutoff
    Mask,
    /// Alpha blending
    Blend,
}

/// Material type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum MaterialType {
    /// Unlit material (no lighting calculations)
    Unlit,
    /// Standard PBR material
    #[default]
    Standard,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_alpha_mode_default() {
        assert_eq!(AlphaMode::default(), AlphaMode::Opaque);
    }

    #[test]
    fn test_material_type_default() {
        assert_eq!(MaterialType::default(), MaterialType::Standard);
    }
}
