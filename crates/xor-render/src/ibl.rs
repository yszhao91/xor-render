/// Image-Based Lighting (IBL) for PBR rendering
///
/// Provides environment lighting using pre-computed irradiance and
/// radiance maps for realistic ambient lighting.
use serde::{Deserialize, Serialize};

/// Handle to a texture resource
pub type TextureHandle = u64;

/// IBL environment configuration
///
/// Contains pre-computed environment maps for efficient real-time IBL:
/// - Irradiance map: diffuse lighting (low-res cubemap)
/// - Prefiltered map: specular lighting at different roughness levels (mip-mapped cubemap)
/// - BRDF LUT: pre-integrated BRDF lookup table (2D texture)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IblEnvironment {
    /// Diffuse irradiance cubemap (typically 32x32 or 64x64)
    pub irradiance_map: TextureHandle,

    /// Prefiltered specular radiance cubemap with mip levels for different roughness
    pub prefiltered_map: TextureHandle,

    /// BRDF integration lookup table (typically 512x512)
    pub brdf_lut: TextureHandle,

    /// Global intensity multiplier for environment lighting
    pub intensity: f32,

    /// Optional rotation of environment map (in radians)
    pub rotation: f32,
}

impl IblEnvironment {
    /// Create a new IBL environment with given texture handles
    pub fn new(
        irradiance_map: TextureHandle,
        prefiltered_map: TextureHandle,
        brdf_lut: TextureHandle,
    ) -> Self {
        Self {
            irradiance_map,
            prefiltered_map,
            brdf_lut,
            intensity: 1.0,
            rotation: 0.0,
        }
    }

    /// Set environment intensity
    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity.max(0.0);
        self
    }

    /// Set environment rotation (in radians)
    pub fn with_rotation(mut self, rotation: f32) -> Self {
        self.rotation = rotation;
        self
    }

    /// Check if environment is active (intensity > 0)
    pub fn is_active(&self) -> bool {
        self.intensity > 0.0
    }
}

/// IBL diffuse contribution parameters
#[derive(Debug, Clone, Copy)]
pub struct IblDiffuse {
    /// Surface normal (normalized)
    pub normal: [f32; 3],

    /// Surface albedo color
    pub albedo: [f32; 3],

    /// Ambient occlusion factor [0, 1]
    pub ao: f32,
}

impl IblDiffuse {
    /// Create new IBL diffuse parameters
    pub fn new(normal: [f32; 3], albedo: [f32; 3], ao: f32) -> Self {
        Self { normal, albedo, ao }
    }
}

/// IBL specular contribution parameters
#[derive(Debug, Clone, Copy)]
pub struct IblSpecular {
    /// Surface normal (normalized)
    pub normal: [f32; 3],

    /// View direction (normalized)
    pub view_dir: [f32; 3],

    /// Base reflectivity (F0)
    pub f0: [f32; 3],

    /// Surface roughness [0, 1]
    pub roughness: f32,

    /// Ambient occlusion factor [0, 1]
    pub ao: f32,
}

impl IblSpecular {
    /// Create new IBL specular parameters
    pub fn new(
        normal: [f32; 3],
        view_dir: [f32; 3],
        f0: [f32; 3],
        roughness: f32,
        ao: f32,
    ) -> Self {
        Self {
            normal,
            view_dir,
            f0,
            roughness,
            ao,
        }
    }
}

/// 估算 CPU 预览环境光。
///
/// 该函数不采样环境纹理，只为材质检查器和无 GPU 测试提供确定性的低成本近似。
/// 生产 IBL 必须在具体图形后端中采样辐照度图、预过滤环境图和 BRDF LUT。
///
/// # Arguments
/// * `environment` - IBL environment configuration
/// * `diffuse` - Diffuse contribution parameters
/// * `specular` - Specular contribution parameters
///
/// # Returns
/// 返回近似环境光贡献 [R, G, B]。
pub fn estimate_ibl_preview(
    environment: &IblEnvironment,
    diffuse: &IblDiffuse,
    specular: &IblSpecular,
) -> [f32; 3] {
    if !environment.is_active() {
        return [0.0, 0.0, 0.0];
    }

    let n_dot_v = specular
        .normal
        .iter()
        .zip(specular.view_dir)
        .map(|(normal, view)| normal * view)
        .sum::<f32>()
        .clamp(0.0, 1.0);
    let fresnel = (1.0 - n_dot_v).powi(5);
    let diffuse_scale = diffuse.ao.clamp(0.0, 1.0) * environment.intensity * 0.03;
    let specular_scale = specular.ao.clamp(0.0, 1.0)
        * environment.intensity
        * (1.0 - specular.roughness.clamp(0.0, 1.0) * 0.5)
        * 0.02;

    std::array::from_fn(|channel| {
        let f0 = specular.f0[channel].clamp(0.0, 1.0);
        let approximate_fresnel = f0 + (1.0 - f0) * fresnel;
        diffuse.albedo[channel].max(0.0) * diffuse_scale + approximate_fresnel * specular_scale
    })
}

/// 生成用于 CPU 预览的近似 BRDF 查找表。
///
/// 这不是重要性采样积分结果，不能作为生产渲染资产。
///
/// # Arguments
/// * `resolution` - Texture resolution (typically 512)
///
/// # Returns
/// Flattened array of [R, G] values (scale and bias for Fresnel)
pub fn generate_brdf_preview_lut(resolution: usize) -> Vec<[f32; 2]> {
    let mut lut = Vec::with_capacity(resolution * resolution);

    for y in 0..resolution {
        for x in 0..resolution {
            let n_dot_v = (x as f32 + 0.5) / resolution as f32;
            let roughness = (y as f32 + 0.5) / resolution as f32;

            // Simplified integration (actual implementation uses importance sampling)
            let scale = (1.0 - roughness) * (1.0 - (1.0 - n_dot_v).powi(5));
            let bias = roughness * (1.0 - n_dot_v).powi(5);

            lut.push([scale, bias]);
        }
    }

    lut
}

#[cfg(test)]
mod tests;
