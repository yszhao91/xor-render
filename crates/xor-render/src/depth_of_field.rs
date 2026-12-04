use xor_math::Vec3;

/// 散景形状
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BokehShape {
    /// 圆形
    Circle,
    /// 六边形
    Hexagon,
    /// 八边形
    Octagon,
}

impl BokehShape {
    /// 获取采样点数量
    pub fn sample_count(&self) -> usize {
        match self {
            BokehShape::Circle => 16,
            BokehShape::Hexagon => 6,
            BokehShape::Octagon => 8,
        }
    }
}

/// 模糊质量
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlurQuality {
    /// 低质量（快速）
    Low,
    /// 中等质量
    Medium,
    /// 高质量（慢速）
    High,
}

impl BlurQuality {
    /// 获取采样环数
    pub fn ring_count(&self) -> usize {
        match self {
            BlurQuality::Low => 2,
            BlurQuality::Medium => 3,
            BlurQuality::High => 5,
        }
    }
}

/// 景深设置
#[derive(Debug, Clone)]
pub struct DofSettings {
    /// 焦距（米）
    pub focus_distance: f32,
    /// 光圈大小（f-stop）
    pub aperture: f32,
    /// 焦距长度（毫米）
    pub focal_length: f32,
    /// 散景形状
    pub bokeh_shape: BokehShape,
    /// 模糊质量
    pub blur_quality: BlurQuality,
    /// 最大模糊半径（像素）
    pub max_blur_radius: f32,
}

impl DofSettings {
    pub fn new() -> Self {
        Self {
            focus_distance: 10.0,
            aperture: 2.8,
            focal_length: 50.0,
            bokeh_shape: BokehShape::Circle,
            blur_quality: BlurQuality::Medium,
            max_blur_radius: 20.0,
        }
    }

    pub fn with_focus_distance(mut self, distance: f32) -> Self {
        self.focus_distance = distance.max(0.1);
        self
    }

    pub fn with_aperture(mut self, aperture: f32) -> Self {
        self.aperture = aperture.max(0.1);
        self
    }

    pub fn with_focal_length(mut self, length: f32) -> Self {
        self.focal_length = length.max(1.0);
        self
    }

    pub fn with_bokeh_shape(mut self, shape: BokehShape) -> Self {
        self.bokeh_shape = shape;
        self
    }

    pub fn with_blur_quality(mut self, quality: BlurQuality) -> Self {
        self.blur_quality = quality;
        self
    }
}

impl Default for DofSettings {
    fn default() -> Self {
        Self::new()
    }
}

/// 景深效果
pub struct DofEffect {
    settings: DofSettings,
}

impl DofEffect {
    pub fn new(settings: DofSettings) -> Self {
        Self { settings }
    }

    pub fn settings(&self) -> &DofSettings {
        &self.settings
    }

    pub fn set_settings(&mut self, settings: DofSettings) {
        self.settings = settings;
    }

    /// 计算模糊圆（Circle of Confusion）大小
    pub fn calculate_coc(&self, depth: f32) -> f32 {
        if depth <= 0.0 {
            return 0.0;
        }

        let focus = self.settings.focus_distance;
        let aperture = self.settings.aperture;

        // 使用简化的CoC公式：CoC = |depth - focus| * aperture / focus
        // 这样可以产生更明显的景深效果
        let distance_diff = (depth - focus).abs();
        let coc = (distance_diff * aperture) / focus;
        coc.min(self.settings.max_blur_radius)
    }

    /// 判断深度是否在焦平面内
    pub fn is_in_focus(&self, depth: f32, threshold: f32) -> bool {
        let coc = self.calculate_coc(depth);
        coc < threshold
    }

    /// 应用景深效果（简化版本，实际需要采样周围像素）
    pub fn apply(&self, color: Vec3, depth: f32) -> Vec3 {
        let coc = self.calculate_coc(depth);

        // 简化：根据CoC大小调整颜色强度（实际应该进行模糊采样）
        let blur_factor = (coc / self.settings.max_blur_radius).min(1.0);
        color * (1.0 - blur_factor * 0.3)
    }

    /// 计算近景模糊量
    pub fn near_blur_amount(&self, depth: f32) -> f32 {
        if depth >= self.settings.focus_distance {
            return 0.0;
        }

        let coc = self.calculate_coc(depth);
        (coc / self.settings.max_blur_radius).min(1.0)
    }

    /// 计算远景模糊量
    pub fn far_blur_amount(&self, depth: f32) -> f32 {
        if depth <= self.settings.focus_distance {
            return 0.0;
        }

        let coc = self.calculate_coc(depth);
        (coc / self.settings.max_blur_radius).min(1.0)
    }

    /// 获取采样点总数
    pub fn total_sample_count(&self) -> usize {
        let rings = self.settings.blur_quality.ring_count();
        let samples_per_ring = self.settings.bokeh_shape.sample_count();
        rings * samples_per_ring
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dof_settings_creation() {
        let settings = DofSettings::new();
        assert_eq!(settings.focus_distance, 10.0);
        assert_eq!(settings.aperture, 2.8);
        assert_eq!(settings.focal_length, 50.0);
    }

    #[test]
    fn test_dof_settings_builder() {
        let settings = DofSettings::new()
            .with_focus_distance(5.0)
            .with_aperture(1.8);
        assert_eq!(settings.focus_distance, 5.0);
        assert_eq!(settings.aperture, 1.8);
    }

    #[test]
    fn test_bokeh_shape_samples() {
        assert_eq!(BokehShape::Circle.sample_count(), 16);
        assert_eq!(BokehShape::Hexagon.sample_count(), 6);
        assert_eq!(BokehShape::Octagon.sample_count(), 8);
    }

    #[test]
    fn test_blur_quality_rings() {
        assert_eq!(BlurQuality::Low.ring_count(), 2);
        assert_eq!(BlurQuality::Medium.ring_count(), 3);
        assert_eq!(BlurQuality::High.ring_count(), 5);
    }

    #[test]
    fn test_dof_effect_creation() {
        let settings = DofSettings::new();
        let effect = DofEffect::new(settings);
        assert_eq!(effect.settings().focus_distance, 10.0);
    }

    #[test]
    fn test_calculate_coc_at_focus() {
        let settings = DofSettings::new().with_focus_distance(10.0);
        let effect = DofEffect::new(settings);
        let coc = effect.calculate_coc(10.0);
        assert!(coc < 0.1); // 焦平面上CoC应该很小
    }

    #[test]
    fn test_calculate_coc_out_of_focus() {
        let settings = DofSettings::new().with_focus_distance(10.0);
        let effect = DofEffect::new(settings);
        let coc_near = effect.calculate_coc(5.0);
        let coc_far = effect.calculate_coc(20.0);
        assert!(coc_near > 0.0);
        assert!(coc_far > 0.0);
    }

    #[test]
    fn test_is_in_focus() {
        let settings = DofSettings::new()
            .with_focus_distance(10.0)
            .with_aperture(1.4);
        let effect = DofEffect::new(settings);

        // 焦点处CoC应该为0
        assert!(effect.is_in_focus(10.0, 1.0));
        // 5米处CoC = |5-10| * 1.4 / 10 = 0.7，小于阈值1.0，仍在焦内
        assert!(effect.is_in_focus(5.0, 1.0));
        // 1米处CoC = |1-10| * 1.4 / 10 = 1.26，大于阈值1.0，焦外
        assert!(!effect.is_in_focus(1.0, 1.0));
    }

    #[test]
    fn test_near_blur_amount() {
        let settings = DofSettings::new().with_focus_distance(10.0);
        let effect = DofEffect::new(settings);
        let near_blur = effect.near_blur_amount(5.0);
        let far_blur = effect.near_blur_amount(20.0);
        assert!(near_blur > 0.0);
        assert_eq!(far_blur, 0.0);
    }

    #[test]
    fn test_far_blur_amount() {
        let settings = DofSettings::new().with_focus_distance(10.0);
        let effect = DofEffect::new(settings);
        let near_blur = effect.far_blur_amount(5.0);
        let far_blur = effect.far_blur_amount(20.0);
        assert_eq!(near_blur, 0.0);
        assert!(far_blur > 0.0);
    }

    #[test]
    fn test_total_sample_count() {
        let settings = DofSettings::new()
            .with_bokeh_shape(BokehShape::Hexagon)
            .with_blur_quality(BlurQuality::Medium);
        let effect = DofEffect::new(settings);
        assert_eq!(effect.total_sample_count(), 18); // 3 rings * 6 samples
    }

    #[test]
    fn test_apply_effect() {
        let settings = DofSettings::new();
        let effect = DofEffect::new(settings);
        let color = Vec3::ONE;
        let result = effect.apply(color, 5.0);
        assert!(result.length() > 0.0);
    }
}
