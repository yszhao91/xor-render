/// Post-processing effect types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostProcessEffect {
    /// Bloom effect (glow)
    Bloom,
    /// Tone mapping
    ToneMapping,
    /// Color grading
    ColorGrading,
    /// Vignette effect
    Vignette,
    /// Chromatic aberration
    ChromaticAberration,
    /// Film grain
    FilmGrain,
    /// Depth of field
    DepthOfField,
    /// Motion blur
    MotionBlur,
}

/// Bloom effect parameters
#[derive(Debug, Clone)]
pub struct BloomParams {
    /// Bloom intensity
    pub intensity: f32,
    /// Bloom threshold (brightness threshold)
    pub threshold: f32,
    /// Bloom radius
    pub radius: f32,
    /// Number of blur passes
    pub blur_passes: u32,
}

impl Default for BloomParams {
    fn default() -> Self {
        Self {
            intensity: 1.0,
            threshold: 1.0,
            radius: 5.0,
            blur_passes: 5,
        }
    }
}

/// Tone mapping operators
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToneMappingOperator {
    /// Linear tone mapping
    Linear,
    /// Reinhard tone mapping
    Reinhard,
    /// ACES filmic tone mapping
    AcesFilmic,
    /// Uncharted 2 tone mapping
    Uncharted2,
}

/// Tone mapping parameters
#[derive(Debug, Clone)]
pub struct ToneMappingParams {
    /// Tone mapping operator
    pub operator: ToneMappingOperator,
    /// Exposure adjustment
    pub exposure: f32,
    /// White point (for Reinhard)
    pub white_point: f32,
}

impl Default for ToneMappingParams {
    fn default() -> Self {
        Self {
            operator: ToneMappingOperator::AcesFilmic,
            exposure: 1.0,
            white_point: 11.2,
        }
    }
}

/// Color grading parameters
#[derive(Debug, Clone)]
pub struct ColorGradingParams {
    /// Saturation adjustment
    pub saturation: f32,
    /// Contrast adjustment
    pub contrast: f32,
    /// Brightness adjustment
    pub brightness: f32,
    /// Color temperature shift
    pub temperature: f32,
    /// Tint adjustment
    pub tint: f32,
}

impl Default for ColorGradingParams {
    fn default() -> Self {
        Self {
            saturation: 1.0,
            contrast: 1.0,
            brightness: 0.0,
            temperature: 0.0,
            tint: 0.0,
        }
    }
}

/// Vignette effect parameters
#[derive(Debug, Clone)]
pub struct VignetteParams {
    /// Vignette intensity
    pub intensity: f32,
    /// Vignette smoothness
    pub smoothness: f32,
    /// Vignette roundness
    pub roundness: f32,
}

impl Default for VignetteParams {
    fn default() -> Self {
        Self {
            intensity: 0.5,
            smoothness: 0.5,
            roundness: 1.0,
        }
    }
}

/// Chromatic aberration parameters
#[derive(Debug, Clone)]
pub struct ChromaticAberrationParams {
    /// Aberration intensity
    pub intensity: f32,
    /// Number of samples
    pub samples: u32,
}

impl Default for ChromaticAberrationParams {
    fn default() -> Self {
        Self {
            intensity: 0.01,
            samples: 3,
        }
    }
}

/// Film grain parameters
#[derive(Debug, Clone)]
pub struct FilmGrainParams {
    /// Grain intensity
    pub intensity: f32,
    /// Grain size
    pub size: f32,
    /// Colored grain
    pub colored: bool,
}

impl Default for FilmGrainParams {
    fn default() -> Self {
        Self {
            intensity: 0.1,
            size: 1.0,
            colored: false,
        }
    }
}

/// Post-process stack
#[derive(Debug, Clone, Default)]
pub struct PostProcessStack {
    /// Bloom parameters
    pub bloom: Option<BloomParams>,
    /// Tone mapping parameters
    pub tone_mapping: Option<ToneMappingParams>,
    /// Color grading parameters
    pub color_grading: Option<ColorGradingParams>,
    /// Vignette parameters
    pub vignette: Option<VignetteParams>,
    /// Chromatic aberration parameters
    pub chromatic_aberration: Option<ChromaticAberrationParams>,
    /// Film grain parameters
    pub film_grain: Option<FilmGrainParams>,
}

impl PostProcessStack {
    /// Create a new empty post-process stack
    pub fn new() -> Self {
        Self::default()
    }

    /// Enable bloom effect
    pub fn with_bloom(mut self, params: BloomParams) -> Self {
        self.bloom = Some(params);
        self
    }

    /// Enable tone mapping
    pub fn with_tone_mapping(mut self, params: ToneMappingParams) -> Self {
        self.tone_mapping = Some(params);
        self
    }

    /// Enable color grading
    pub fn with_color_grading(mut self, params: ColorGradingParams) -> Self {
        self.color_grading = Some(params);
        self
    }

    /// Enable vignette effect
    pub fn with_vignette(mut self, params: VignetteParams) -> Self {
        self.vignette = Some(params);
        self
    }

    /// Enable chromatic aberration
    pub fn with_chromatic_aberration(mut self, params: ChromaticAberrationParams) -> Self {
        self.chromatic_aberration = Some(params);
        self
    }

    /// Enable film grain
    pub fn with_film_grain(mut self, params: FilmGrainParams) -> Self {
        self.film_grain = Some(params);
        self
    }

    /// Check if any effects are enabled
    pub fn has_effects(&self) -> bool {
        self.bloom.is_some()
            || self.tone_mapping.is_some()
            || self.color_grading.is_some()
            || self.vignette.is_some()
            || self.chromatic_aberration.is_some()
            || self.film_grain.is_some()
    }

    /// Get enabled effects
    pub fn enabled_effects(&self) -> Vec<PostProcessEffect> {
        let mut effects = Vec::new();
        if self.bloom.is_some() {
            effects.push(PostProcessEffect::Bloom);
        }
        if self.tone_mapping.is_some() {
            effects.push(PostProcessEffect::ToneMapping);
        }
        if self.color_grading.is_some() {
            effects.push(PostProcessEffect::ColorGrading);
        }
        if self.vignette.is_some() {
            effects.push(PostProcessEffect::Vignette);
        }
        if self.chromatic_aberration.is_some() {
            effects.push(PostProcessEffect::ChromaticAberration);
        }
        if self.film_grain.is_some() {
            effects.push(PostProcessEffect::FilmGrain);
        }
        effects
    }
}

#[cfg(test)]
mod tests;
