/// 中文说明：光源类型枚举
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightType {
    /// 方向光（太阳光）
    Directional,
    /// 点光源（灯泡）
    Point,
    /// 聚光灯（手电筒）
    Spot,
    /// 环境光
    Ambient,
}

/// 中文说明：光源颜色和强度
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub intensity: f32,
}

impl LightColor {
    pub fn new(r: f32, g: f32, b: f32, intensity: f32) -> Self {
        Self { r, g, b, intensity }
    }

    pub fn white(intensity: f32) -> Self {
        Self::new(1.0, 1.0, 1.0, intensity)
    }

    pub fn rgb(&self) -> [f32; 3] {
        [self.r, self.g, self.b]
    }
}

impl Default for LightColor {
    fn default() -> Self {
        Self::white(1.0)
    }
}

/// 中文说明：方向光（平行光）
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectionalLight {
    pub color: LightColor,
    pub direction: [f32; 3],
    pub cast_shadows: bool,
}

impl DirectionalLight {
    pub fn new(direction: [f32; 3], color: LightColor) -> Self {
        Self {
            color,
            direction,
            cast_shadows: true,
        }
    }

    pub fn with_shadows(mut self, cast_shadows: bool) -> Self {
        self.cast_shadows = cast_shadows;
        self
    }
}

impl Default for DirectionalLight {
    fn default() -> Self {
        Self::new([0.0, -1.0, 0.0], LightColor::white(1.0))
    }
}

/// 中文说明：点光源
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointLight {
    pub color: LightColor,
    pub position: [f32; 3],
    pub range: f32,
    pub attenuation: f32,
    pub cast_shadows: bool,
}

impl PointLight {
    pub fn new(position: [f32; 3], color: LightColor, range: f32) -> Self {
        Self {
            color,
            position,
            range,
            attenuation: 1.0,
            cast_shadows: false,
        }
    }

    pub fn with_attenuation(mut self, attenuation: f32) -> Self {
        self.attenuation = attenuation;
        self
    }

    pub fn with_shadows(mut self, cast_shadows: bool) -> Self {
        self.cast_shadows = cast_shadows;
        self
    }
}

/// 中文说明：聚光灯
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpotLight {
    pub color: LightColor,
    pub position: [f32; 3],
    pub direction: [f32; 3],
    pub range: f32,
    pub inner_angle: f32,
    pub outer_angle: f32,
    pub attenuation: f32,
    pub cast_shadows: bool,
}

impl SpotLight {
    pub fn new(
        position: [f32; 3],
        direction: [f32; 3],
        color: LightColor,
        range: f32,
        inner_angle: f32,
        outer_angle: f32,
    ) -> Self {
        Self {
            color,
            position,
            direction,
            range,
            inner_angle,
            outer_angle,
            attenuation: 1.0,
            cast_shadows: false,
        }
    }

    pub fn with_attenuation(mut self, attenuation: f32) -> Self {
        self.attenuation = attenuation;
        self
    }

    pub fn with_shadows(mut self, cast_shadows: bool) -> Self {
        self.cast_shadows = cast_shadows;
        self
    }
}

/// 中文说明：环境光
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AmbientLight {
    pub color: LightColor,
}

impl AmbientLight {
    pub fn new(color: LightColor) -> Self {
        Self { color }
    }
}

impl Default for AmbientLight {
    fn default() -> Self {
        Self::new(LightColor::new(0.1, 0.1, 0.1, 1.0))
    }
}

/// 中文说明：光源数据（统一表示）
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Light {
    Directional(DirectionalLight),
    Point(PointLight),
    Spot(SpotLight),
    Ambient(AmbientLight),
}

impl Light {
    pub fn light_type(&self) -> LightType {
        match self {
            Light::Directional(_) => LightType::Directional,
            Light::Point(_) => LightType::Point,
            Light::Spot(_) => LightType::Spot,
            Light::Ambient(_) => LightType::Ambient,
        }
    }

    pub fn color(&self) -> LightColor {
        match self {
            Light::Directional(l) => l.color,
            Light::Point(l) => l.color,
            Light::Spot(l) => l.color,
            Light::Ambient(l) => l.color,
        }
    }

    pub fn cast_shadows(&self) -> bool {
        match self {
            Light::Directional(l) => l.cast_shadows,
            Light::Point(l) => l.cast_shadows,
            Light::Spot(l) => l.cast_shadows,
            Light::Ambient(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_light_color() {
        let color = LightColor::white(2.0);
        assert_eq!(color.r, 1.0);
        assert_eq!(color.intensity, 2.0);
        assert_eq!(color.rgb(), [1.0, 1.0, 1.0]);
    }

    #[test]
    fn test_directional_light() {
        let light = DirectionalLight::new([0.0, -1.0, 0.0], LightColor::white(1.0));
        assert_eq!(light.direction, [0.0, -1.0, 0.0]);
        assert!(light.cast_shadows);
    }

    #[test]
    fn test_point_light() {
        let light =
            PointLight::new([0.0, 5.0, 0.0], LightColor::white(10.0), 20.0).with_attenuation(0.5);
        assert_eq!(light.position, [0.0, 5.0, 0.0]);
        assert_eq!(light.range, 20.0);
        assert_eq!(light.attenuation, 0.5);
    }

    #[test]
    fn test_spot_light() {
        let light = SpotLight::new(
            [0.0, 5.0, 0.0],
            [0.0, -1.0, 0.0],
            LightColor::white(5.0),
            15.0,
            30.0,
            45.0,
        );
        assert_eq!(light.inner_angle, 30.0);
        assert_eq!(light.outer_angle, 45.0);
    }

    #[test]
    fn test_ambient_light() {
        let light = AmbientLight::default();
        assert_eq!(light.color.r, 0.1);
        assert_eq!(light.color.intensity, 1.0);
    }

    #[test]
    fn test_light_enum() {
        let dir_light = Light::Directional(DirectionalLight::default());
        assert_eq!(dir_light.light_type(), LightType::Directional);
        assert!(dir_light.cast_shadows());

        let point_light = Light::Point(PointLight::new(
            [0.0, 0.0, 0.0],
            LightColor::white(1.0),
            10.0,
        ));
        assert_eq!(point_light.light_type(), LightType::Point);
        assert!(!point_light.cast_shadows());
    }
}
