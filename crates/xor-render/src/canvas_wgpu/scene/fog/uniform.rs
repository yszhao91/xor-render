//! 48B派生参数仅随原帧Uniform传递，不建立环境作者缓存或新账本。
use crate::canvas_scene::CanvasHeightFog;
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(in crate::canvas_wgpu) struct FogUniform {
    pub color_opacity: [f32; 4],
    pub density_height: [f32; 4],
    pub distance: [f32; 4],
}
impl FogUniform {
    pub(in crate::canvas_wgpu) fn from_input(input: Option<&CanvasHeightFog>) -> Self {
        let Some(fog) = input else {
            return Self::default();
        };
        Self {
            color_opacity: [
                fog.color_linear[0],
                fog.color_linear[1],
                fog.color_linear[2],
                fog.max_opacity,
            ],
            density_height: [
                1. / fog.attenuation_distance_m,
                fog.height_falloff_per_m,
                fog.base_height_m as f32,
                0.,
            ],
            distance: [fog.start_distance_m, fog.max_distance_m, 0., 0.],
        }
    }
}
