/// 天空盒渲染系统
///
/// 提供立方体贴图天空盒和程序化天空渲染
use xor_asset::AssetId;

/// 天空盒类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkyboxType {
    /// 立方体贴图天空盒
    Cubemap,
    /// 程序化天空（大气散射）
    Procedural,
    /// 全景天空盒（等距柱状投影）
    Equirectangular,
}

/// 立方体贴图天空盒
#[derive(Debug, Clone)]
pub struct CubemapSkybox {
    /// 立方体贴图纹理 ID
    pub cubemap_texture: AssetId,
    /// 亮度
    pub intensity: f32,
    /// 旋转角度（弧度）
    pub rotation: f32,
}

impl CubemapSkybox {
    /// 创建立方体贴图天空盒
    pub fn new(cubemap_texture: AssetId) -> Self {
        Self {
            cubemap_texture,
            intensity: 1.0,
            rotation: 0.0,
        }
    }

    /// 设置亮度
    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity.max(0.0);
        self
    }

    /// 设置旋转角度
    pub fn with_rotation(mut self, rotation: f32) -> Self {
        self.rotation = rotation;
        self
    }
}

/// 程序化天空参数
#[derive(Debug, Clone, Copy)]
pub struct ProceduralSkyParams {
    /// 太阳方向
    pub sun_direction: [f32; 3],
    /// 太阳强度
    pub sun_intensity: f32,
    /// 太阳大小
    pub sun_size: f32,
    /// 大气厚度
    pub atmosphere_thickness: f32,
    /// 瑞利散射系数
    pub rayleigh_coefficient: [f32; 3],
    /// 米氏散射系数
    pub mie_coefficient: f32,
    /// 地平线颜色
    pub horizon_color: [f32; 3],
    /// 天顶颜色
    pub zenith_color: [f32; 3],
}

impl Default for ProceduralSkyParams {
    fn default() -> Self {
        Self {
            sun_direction: [0.0, 0.5, 0.5],
            sun_intensity: 20.0,
            sun_size: 0.05,
            atmosphere_thickness: 1.0,
            rayleigh_coefficient: [5.8, 13.5, 33.1], // 蓝色天空
            mie_coefficient: 21.0,
            horizon_color: [0.8, 0.9, 1.0],
            zenith_color: [0.2, 0.5, 1.0],
        }
    }
}

impl ProceduralSkyParams {
    /// 创建默认参数
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置太阳方向
    pub fn with_sun_direction(mut self, direction: [f32; 3]) -> Self {
        self.sun_direction = direction;
        self
    }

    /// 设置太阳强度
    pub fn with_sun_intensity(mut self, intensity: f32) -> Self {
        self.sun_intensity = intensity.max(0.0);
        self
    }

    /// 设置大气厚度
    pub fn with_atmosphere_thickness(mut self, thickness: f32) -> Self {
        self.atmosphere_thickness = thickness.clamp(0.0, 10.0);
        self
    }

    /// 创建日出/日落参数
    pub fn sunset() -> Self {
        Self {
            sun_direction: [0.7, 0.1, 0.0],
            sun_intensity: 15.0,
            sun_size: 0.08,
            atmosphere_thickness: 1.5,
            rayleigh_coefficient: [8.0, 10.0, 15.0], // 橙红色
            mie_coefficient: 25.0,
            horizon_color: [1.0, 0.6, 0.3],
            zenith_color: [0.3, 0.4, 0.8],
        }
    }

    /// 创建夜晚参数
    pub fn night() -> Self {
        Self {
            sun_direction: [0.0, -1.0, 0.0],
            sun_intensity: 0.1,
            sun_size: 0.0,
            atmosphere_thickness: 0.5,
            rayleigh_coefficient: [1.0, 1.5, 3.0],
            mie_coefficient: 5.0,
            horizon_color: [0.1, 0.1, 0.2],
            zenith_color: [0.0, 0.0, 0.1],
        }
    }
}

/// 程序化天空盒
#[derive(Debug, Clone)]
pub struct ProceduralSkybox {
    /// 天空参数
    pub params: ProceduralSkyParams,
}

impl ProceduralSkybox {
    /// 创建程序化天空盒
    pub fn new(params: ProceduralSkyParams) -> Self {
        Self { params }
    }

    /// 创建默认天空盒
    pub fn default_sky() -> Self {
        Self::new(ProceduralSkyParams::default())
    }

    /// 创建日落天空盒
    pub fn sunset_sky() -> Self {
        Self::new(ProceduralSkyParams::sunset())
    }

    /// 创建夜晚天空盒
    pub fn night_sky() -> Self {
        Self::new(ProceduralSkyParams::night())
    }
}

impl Default for ProceduralSkybox {
    fn default() -> Self {
        Self::default_sky()
    }
}

/// 全景天空盒
#[derive(Debug, Clone)]
pub struct EquirectangularSkybox {
    /// 全景纹理 ID
    pub texture: AssetId,
    /// 亮度
    pub intensity: f32,
    /// 旋转角度（弧度）
    pub rotation: f32,
}

impl EquirectangularSkybox {
    /// 创建全景天空盒
    pub fn new(texture: AssetId) -> Self {
        Self {
            texture,
            intensity: 1.0,
            rotation: 0.0,
        }
    }

    /// 设置亮度
    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity.max(0.0);
        self
    }

    /// 设置旋转角度
    pub fn with_rotation(mut self, rotation: f32) -> Self {
        self.rotation = rotation;
        self
    }
}

/// 天空盒
#[derive(Debug, Clone)]
pub enum Skybox {
    /// 立方体贴图天空盒
    Cubemap(CubemapSkybox),
    /// 程序化天空盒
    Procedural(ProceduralSkybox),
    /// 全景天空盒
    Equirectangular(EquirectangularSkybox),
}

impl Skybox {
    /// 获取天空盒类型
    pub fn skybox_type(&self) -> SkyboxType {
        match self {
            Skybox::Cubemap(_) => SkyboxType::Cubemap,
            Skybox::Procedural(_) => SkyboxType::Procedural,
            Skybox::Equirectangular(_) => SkyboxType::Equirectangular,
        }
    }

    /// 创建立方体贴图天空盒
    pub fn cubemap(texture: AssetId) -> Self {
        Skybox::Cubemap(CubemapSkybox::new(texture))
    }

    /// 创建程序化天空盒
    pub fn procedural(params: ProceduralSkyParams) -> Self {
        Skybox::Procedural(ProceduralSkybox::new(params))
    }

    /// 创建全景天空盒
    pub fn equirectangular(texture: AssetId) -> Self {
        Skybox::Equirectangular(EquirectangularSkybox::new(texture))
    }
}

#[cfg(test)]
mod tests;
