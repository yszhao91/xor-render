//! Scene Uniform ABI15：768B，明确原保留位的太阳照度，既有雾、天气和场景参数偏移不变。
use bytemuck::{Pod, Zeroable};
/// 与 WGSL 布局同步的场景参数版本；诊断从此处读取，禁止保留旧硬编码版本。
pub(super) const SCENE_PARAMS_ABI_VERSION: u32 = 15;
pub(in crate::canvas_wgpu) const SCENE_PARAMS_SIZE: u64 = std::mem::size_of::<SceneParams>() as u64;

/// 与WGSL vec3f32+u32一致的16B块；掩码不得经浮点编码。
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(super) struct DirectionalVector {
    pub(super) xyz: [f32; 3],
    pub(super) mask: u32,
}

impl DirectionalVector {
    pub(super) fn new(vector: [f32; 4], mask: u32) -> Self {
        Self {
            xyz: [vector[0], vector[1], vector[2]],
            mask,
        }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct SceneParams {
    pub(super) view_projection: [[f32; 4]; 4],
    pub(super) light_view_projection: [[f32; 4]; 4],
    pub(super) camera_position: [f32; 4],
    pub(super) directional_direction: DirectionalVector,
    pub(super) directional_radiance: DirectionalVector,
    pub(super) local_positions_range: [[f32; 4]; 4],
    pub(super) local_directions_cone: [[f32; 4]; 4],
    pub(super) local_radiance_kind: [[f32; 4]; 4],
    /// local count、GPU灯行数、相机可见层、策略bit0禁用编辑交互；均完整u32。
    pub(super) light_counts: [u32; 4],
    pub(super) shadow_params: [f32; 4],
    pub(super) cluster_grid: [u32; 4],
    pub(super) viewport_origin: [f32; 4],
    pub(super) depth_forward: [f32; 4],
    pub(super) depth_slice: [f32; 4],
    pub(super) depth_grid: [u32; 4],
    pub(super) canvas_clear_color: [f32; 4],
    /// 四灯Uniform兼容路线的完整整数照明掩码，源索引与原四行一致。
    pub(super) local_illumination_masks: [u32; 4],
    /// Sky写入去平移射线矩阵；CAD写入当前视图完整逆VP供owner平面方程重建。
    pub(super) ray_reconstruction_matrix: [[f32; 4]; 4],
    pub(super) fog_color_opacity: [f32; 4],
    pub(super) fog_density_height: [f32; 4],
    pub(super) fog_distance: [f32; 2],
    pub(super) sky_solar_illuminance: f32,
    pub(super) atmosphere_padding: f32,
    /// 当前物理视口 x、y、宽、高；用于owner平面按实际像素反投影。
    pub(super) viewport_rect: [f32; 4],
    /// x为原Host模拟秒；yzw为从眼点朝场景的单位前向，与当前局部框架一致。
    pub(super) shader_frame: [f32; 4],
    pub(super) weather: super::view_params::atmosphere::WeatherUniform,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scene_uniform_abi15_keeps_original_offsets_and_typed_masks() {
        assert_eq!(SCENE_PARAMS_ABI_VERSION, 15);
        assert_eq!(
            std::mem::offset_of!(SceneParams, sky_solar_illuminance),
            616
        );
        assert_eq!(SCENE_PARAMS_SIZE, 768);
        assert_eq!(std::mem::offset_of!(SceneParams, weather), 656);
        assert_eq!(std::mem::offset_of!(SceneParams, shader_frame), 640);
        assert_eq!(
            std::mem::offset_of!(SceneParams, ray_reconstruction_matrix),
            512
        );
        assert_eq!(std::mem::offset_of!(SceneParams, fog_color_opacity), 576);
        assert_eq!(std::mem::offset_of!(SceneParams, fog_density_height), 592);
        assert_eq!(std::mem::offset_of!(SceneParams, fog_distance), 608);
        assert_eq!(std::mem::offset_of!(SceneParams, viewport_rect), 624);
        assert_eq!(std::mem::size_of::<DirectionalVector>(), 16);
        assert_eq!(std::mem::align_of::<DirectionalVector>(), 16);
        assert_eq!(std::mem::offset_of!(DirectionalVector, mask), 12);
        assert_eq!(
            std::mem::offset_of!(SceneParams, directional_direction),
            144
        );
        assert_eq!(std::mem::offset_of!(SceneParams, directional_radiance), 160);
        assert_eq!(
            std::mem::offset_of!(SceneParams, local_illumination_masks),
            496
        );
        assert_eq!(std::mem::offset_of!(SceneParams, canvas_clear_color), 480);
        assert_eq!(std::mem::offset_of!(SceneParams, depth_forward), 432);
        assert_eq!(std::mem::offset_of!(SceneParams, depth_slice), 448);
        assert_eq!(std::mem::offset_of!(SceneParams, depth_grid), 464);
    }
}
