/// BRDF (Bidirectional Reflectance Distribution Function) calculations
///
/// Implements Cook-Torrance specular BRDF and Lambert diffuse BRDF
/// for physically based rendering.
use std::f32::consts::PI;

/// 3D vector type
pub type Vec3 = [f32; 3];

/// Calculate dot product of two vectors, clamped to [0, 1]
#[inline]
fn dot_clamped(a: Vec3, b: Vec3) -> f32 {
    (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).max(0.0)
}

/// Fresnel-Schlick approximation
///
/// Calculates the Fresnel reflectance at a given angle.
/// F0 is the base reflectivity at normal incidence.
///
/// # Arguments
/// * `cos_theta` - Cosine of angle between view direction and half vector
/// * `f0` - Base reflectivity (typically 0.04 for dielectrics, albedo for metals)
pub fn fresnel_schlick(cos_theta: f32, f0: Vec3) -> Vec3 {
    let cos_theta = cos_theta.clamp(0.0, 1.0);
    let one_minus_cos = 1.0 - cos_theta;
    let factor = one_minus_cos.powi(5);

    [
        f0[0] + (1.0 - f0[0]) * factor,
        f0[1] + (1.0 - f0[1]) * factor,
        f0[2] + (1.0 - f0[2]) * factor,
    ]
}

/// GGX/Trowbridge-Reitz normal distribution function
///
/// Calculates the distribution of microfacet normals.
/// Higher roughness = wider distribution.
///
/// # Arguments
/// * `n_dot_h` - Dot product of surface normal and half vector
/// * `roughness` - Surface roughness [0, 1]
pub fn distribution_ggx(n_dot_h: f32, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let n_dot_h2 = n_dot_h * n_dot_h;

    let denom = n_dot_h2 * (a2 - 1.0) + 1.0;
    let denom = PI * denom * denom;

    a2 / denom.max(0.0001)
}

/// Smith-GGX geometry function (single direction)
///
/// Calculates shadowing/masking for a single direction.
///
/// # Arguments
/// * `n_dot_v` - Dot product of normal and view/light direction
/// * `roughness` - Surface roughness [0, 1]
fn geometry_schlick_ggx(n_dot_v: f32, roughness: f32) -> f32 {
    let r = roughness + 1.0;
    let k = (r * r) / 8.0;

    n_dot_v / (n_dot_v * (1.0 - k) + k).max(0.0001)
}

/// Smith geometry function (combined shadowing and masking)
///
/// Calculates the probability that microfacets are visible from both
/// view and light directions.
///
/// # Arguments
/// * `n_dot_v` - Dot product of normal and view direction
/// * `n_dot_l` - Dot product of normal and light direction
/// * `roughness` - Surface roughness [0, 1]
pub fn geometry_smith(n_dot_v: f32, n_dot_l: f32, roughness: f32) -> f32 {
    let ggx1 = geometry_schlick_ggx(n_dot_v, roughness);
    let ggx2 = geometry_schlick_ggx(n_dot_l, roughness);
    ggx1 * ggx2
}

/// Calculate Cook-Torrance specular BRDF
///
/// Returns the specular reflectance for given surface and lighting parameters.
///
/// # Arguments
/// * `normal` - Surface normal (normalized)
/// * `view_dir` - View direction (normalized)
/// * `light_dir` - Light direction (normalized)
/// * `roughness` - Surface roughness [0, 1]
/// * `f0` - Base reflectivity at normal incidence
pub fn cook_torrance_brdf(
    normal: Vec3,
    view_dir: Vec3,
    light_dir: Vec3,
    roughness: f32,
    f0: Vec3,
) -> Vec3 {
    // Calculate half vector
    let h = [
        (view_dir[0] + light_dir[0]) * 0.5,
        (view_dir[1] + light_dir[1]) * 0.5,
        (view_dir[2] + light_dir[2]) * 0.5,
    ];

    // Normalize half vector
    let h_len = (h[0] * h[0] + h[1] * h[1] + h[2] * h[2]).sqrt();
    let h = [h[0] / h_len, h[1] / h_len, h[2] / h_len];

    let n_dot_v = dot_clamped(normal, view_dir);
    let n_dot_l = dot_clamped(normal, light_dir);
    let n_dot_h = dot_clamped(normal, h);
    let v_dot_h = dot_clamped(view_dir, h);

    // Calculate BRDF terms
    let d = distribution_ggx(n_dot_h, roughness);
    let g = geometry_smith(n_dot_v, n_dot_l, roughness);
    let f = fresnel_schlick(v_dot_h, f0);

    // Cook-Torrance specular BRDF
    let numerator = [d * f[0] * g, d * f[1] * g, d * f[2] * g];
    let denominator = (4.0 * n_dot_v * n_dot_l).max(0.0001);

    [
        numerator[0] / denominator,
        numerator[1] / denominator,
        numerator[2] / denominator,
    ]
}

/// Calculate Lambert diffuse BRDF
///
/// Returns the diffuse reflectance (constant for all directions).
///
/// # Arguments
/// * `albedo` - Surface albedo color
pub fn lambert_brdf(albedo: Vec3) -> Vec3 {
    [albedo[0] / PI, albedo[1] / PI, albedo[2] / PI]
}

/// Calculate base reflectivity (F0) for PBR materials
///
/// # Arguments
/// * `albedo` - Surface albedo color
/// * `metallic` - Metallic factor [0 = dielectric, 1 = metal]
pub fn calculate_f0(albedo: Vec3, metallic: f32) -> Vec3 {
    const DIELECTRIC_F0: f32 = 0.04;

    [
        DIELECTRIC_F0 * (1.0 - metallic) + albedo[0] * metallic,
        DIELECTRIC_F0 * (1.0 - metallic) + albedo[1] * metallic,
        DIELECTRIC_F0 * (1.0 - metallic) + albedo[2] * metallic,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPSILON: f32 = 0.0001;

    #[test]
    fn test_fresnel_schlick_normal_incidence() {
        let f0 = [0.04, 0.04, 0.04];
        let result = fresnel_schlick(1.0, f0);
        assert!((result[0] - 0.04).abs() < EPSILON);
    }

    #[test]
    fn test_fresnel_schlick_grazing_angle() {
        let f0 = [0.04, 0.04, 0.04];
        let result = fresnel_schlick(0.0, f0);
        assert!((result[0] - 1.0).abs() < EPSILON);
    }

    #[test]
    fn test_distribution_ggx_smooth() {
        let result = distribution_ggx(1.0, 0.1); // Smooth surface
        assert!(result > 1.0); // Peaked for smooth surfaces
    }

    #[test]
    fn test_distribution_ggx_rough() {
        let result = distribution_ggx(1.0, 1.0);
        assert!(result < 1.0); // Wider distribution for rough surfaces
    }

    #[test]
    fn test_geometry_smith() {
        let result = geometry_smith(1.0, 1.0, 0.5);
        assert!(result > 0.0 && result <= 1.0);
    }

    #[test]
    fn test_cook_torrance_brdf() {
        let normal = [0.0, 1.0, 0.0];
        let view_dir = [0.0, 1.0, 0.0];
        let light_dir = [0.0, 1.0, 0.0];
        let roughness = 0.5;
        let f0 = [0.04, 0.04, 0.04];

        let result = cook_torrance_brdf(normal, view_dir, light_dir, roughness, f0);
        assert!(result[0] >= 0.0);
        assert!(result[1] >= 0.0);
        assert!(result[2] >= 0.0);
    }

    #[test]
    fn test_lambert_brdf() {
        let albedo = [1.0, 1.0, 1.0];
        let result = lambert_brdf(albedo);
        assert!((result[0] - 1.0 / PI).abs() < EPSILON);
    }

    #[test]
    fn test_calculate_f0_dielectric() {
        let albedo = [0.8, 0.8, 0.8];
        let metallic = 0.0;
        let result = calculate_f0(albedo, metallic);
        assert!((result[0] - 0.04).abs() < EPSILON);
    }

    #[test]
    fn test_calculate_f0_metal() {
        let albedo = [0.8, 0.6, 0.4];
        let metallic = 1.0;
        let result = calculate_f0(albedo, metallic);
        assert!((result[0] - 0.8).abs() < EPSILON);
        assert!((result[1] - 0.6).abs() < EPSILON);
        assert!((result[2] - 0.4).abs() < EPSILON);
    }
}
