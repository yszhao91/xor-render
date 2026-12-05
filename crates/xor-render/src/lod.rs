/// LOD (Level of Detail) level
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LodLevel {
    High,
    Medium,
    Low,
    VeryLow,
}

/// LOD configuration
#[derive(Debug, Clone)]
pub struct LodConfig {
    pub distances: [f32; 4], // Distance thresholds for each LOD level
    pub enabled: bool,
}

impl Default for LodConfig {
    fn default() -> Self {
        Self {
            distances: [10.0, 50.0, 100.0, 200.0],
            enabled: true,
        }
    }
}

/// LOD component
#[derive(Debug, Clone)]
pub struct Lod {
    pub config: LodConfig,
    pub current_level: LodLevel,
}

impl Lod {
    pub fn new(config: LodConfig) -> Self {
        Self {
            config,
            current_level: LodLevel::High,
        }
    }

    /// Calculate LOD level based on distance
    pub fn calculate_level(&mut self, distance: f32) {
        if !self.config.enabled {
            self.current_level = LodLevel::High;
            return;
        }

        self.current_level = if distance < self.config.distances[0] {
            LodLevel::High
        } else if distance < self.config.distances[1] {
            LodLevel::Medium
        } else if distance < self.config.distances[2] {
            LodLevel::Low
        } else {
            LodLevel::VeryLow
        };
    }

    /// Get current level
    pub fn current_level(&self) -> LodLevel {
        self.current_level
    }

    /// Set enabled
    pub fn set_enabled(&mut self, enabled: bool) {
        self.config.enabled = enabled;
    }
}

impl Default for Lod {
    fn default() -> Self {
        Self::new(LodConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lod_calculation() {
        let mut lod = Lod::default();

        lod.calculate_level(5.0);
        assert_eq!(lod.current_level(), LodLevel::High);

        lod.calculate_level(30.0);
        assert_eq!(lod.current_level(), LodLevel::Medium);

        lod.calculate_level(75.0);
        assert_eq!(lod.current_level(), LodLevel::Low);

        lod.calculate_level(150.0);
        assert_eq!(lod.current_level(), LodLevel::VeryLow);
    }

    #[test]
    fn test_lod_disabled() {
        let mut lod = Lod::default();
        lod.set_enabled(false);

        lod.calculate_level(1000.0);
        assert_eq!(lod.current_level(), LodLevel::High);
    }
}
