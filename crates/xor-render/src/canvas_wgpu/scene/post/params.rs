//! 逐物理视图Post参数；默认路径仍只写原48B前缀，不制造无关上传。
use super::PostProcessor;
use crate::{
    canvas_wgpu::{uploads::FrameUploads, views::FrameViewsPlan},
    production::{ProductionRendererConfig, SpatialAaMode, TonemapOperator},
};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct PostParams {
    exposure_bloom: [f32; 4],
    inverse_size: [f32; 4],
    options: [u32; 4],
    canvas_centers: [f32; 4],
}

pub(super) fn uniform_stride(alignment: u32) -> u32 {
    let alignment = alignment.max(1);
    64_u32.div_ceil(alignment) * alignment
}

fn effective_bloom_intensity(config: ProductionRendererConfig) -> f32 {
    if config.bloom.enabled {
        config.bloom.intensity
    } else {
        0.0
    }
}

/// 艺术曝光曲线以日落至天文暮光（太阳高度0至-18度）平滑过渡，接受时间回放。
fn sky_compensation(environment: &crate::canvas_scene::CanvasSceneEnvironment) -> f32 {
    if environment.mode == crate::canvas_scene::EnvironmentMode::Disabled {
        return 0.;
    }
    let Some(sky) = &environment.atmosphere else {
        return 0.;
    };
    let t = (-sky.sun_direction_world[1] / 18_f32.to_radians().sin()).clamp(0., 1.);
    let blend = t * t * (3. - 2. * t);
    sky.daylight_exposure_ev * (1. - blend) + sky.night_exposure_ev * blend
}
impl PostParams {
    fn new(config: ProductionRendererConfig, width: u32, height: u32) -> Self {
        Self {
            exposure_bloom: [
                config.exposure_ev,
                config.bloom.threshold,
                config.bloom.knee,
                effective_bloom_intensity(config),
            ],
            inverse_size: [
                1.0 / width.max(1) as f32,
                1.0 / height.max(1) as f32,
                0.0,
                0.0,
            ],
            options: [
                u32::from(config.tonemap == TonemapOperator::Reinhard),
                u32::from(config.spatial_aa != SpatialAaMode::Disabled),
                0,
                config.debug_view as u32,
            ],
            canvas_centers: [0.0; 4],
        }
    }

    fn set_rect(&mut self, rect: crate::canvas::PhysicalCanvasRect) {
        self.canvas_centers = [
            rect.x as f32 + 0.5,
            rect.y as f32 + 0.5,
            (rect.x + rect.width) as f32 - 0.5,
            (rect.y + rect.height) as f32 - 0.5,
        ];
    }
}

impl PostProcessor {
    pub(in crate::canvas_wgpu::scene) fn update(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        config: ProductionRendererConfig,
        extent: [u32; 2],
        views: &FrameViewsPlan,
        environment: &crate::canvas_scene::CanvasSceneEnvironment,
    ) {
        let mut params = PostParams::new(config, extent[0], extent[1]);
        if views.views().is_empty() {
            return;
        }
        uploads.retain_resource(self.uniform_lease.clone());
        let sky_ev = sky_compensation(environment);
        if !Self::per_view(config, views) {
            if views
                .views()
                .iter()
                .all(|v| v.profile != crate::canvas::RenderCanvasProfile::Cad)
            {
                params.exposure_bloom[0] = (config.exposure_ev + sky_ev).clamp(-12., 12.);
            }
            uploads.write(
                encoder,
                &self.uniform,
                0,
                &bytemuck::bytes_of(&params)[..48],
            );
            return;
        }
        // isolation独立于感知AA；AA Disabled也完整上传64B首末texel中心。
        params.options[2] = 1;
        for view in views.views() {
            params.exposure_bloom[0] = if view.profile != crate::canvas::RenderCanvasProfile::Cad
                && config.debug_view == crate::production::DebugViewMode::Lit
            {
                (config.exposure_ev + sky_ev).clamp(-12., 12.)
            } else {
                config.exposure_ev
            };
            params.set_rect(view.rect);
            params.options[3] = if view.profile == crate::canvas::RenderCanvasProfile::Cad {
                0
            } else {
                config.debug_view as u32
            };
            uploads.write(
                encoder,
                &self.uniform,
                u64::from(view.output_slot) * u64::from(self.uniform_stride),
                bytemuck::bytes_of(&params),
            );
        }
    }

    pub(super) fn per_view(config: ProductionRendererConfig, views: &FrameViewsPlan) -> bool {
        config.spatial_aa != SpatialAaMode::Disabled
            || views.isolates_post()
            || config.debug_view != crate::production::DebugViewMode::Lit
    }

    /// 与update的实际复制完全同源；每次copy预留8B暂存对齐余量。
    pub(in crate::canvas_wgpu) fn staging_bytes(
        config: ProductionRendererConfig,
        views: &FrameViewsPlan,
    ) -> u64 {
        if views.views().is_empty() {
            0
        } else if Self::per_view(config, views) {
            views.views().len() as u64 * 72
        } else {
            56
        }
    }

    pub(super) fn draw_stride(
        &self,
        bindings: &super::PostBindings,
        views: &FrameViewsPlan,
    ) -> u32 {
        if bindings.perceptual.is_some()
            || views.isolates_post()
            || self.debug_view != crate::production::DebugViewMode::Lit
        {
            self.uniform_stride
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn daylight_and_night_are_independent_and_disabled_has_no_compensation() {
        use crate::canvas_scene::{CanvasAtmosphere, CanvasSceneEnvironment, EnvironmentMode};
        let mut env = CanvasSceneEnvironment {
            mode: EnvironmentMode::Preview,
            atmosphere: Some(CanvasAtmosphere {
                daylight_exposure_ev: 1.65,
                night_exposure_ev: 6.0,
                sun_direction_world: [0., 1., 0.],
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(super::sky_compensation(&env), 1.65);
        env.atmosphere.as_mut().unwrap().sun_direction_world = [0., -1., 0.];
        assert_eq!(super::sky_compensation(&env), 6.0);
        env.mode = EnvironmentMode::Disabled;
        assert_eq!(super::sky_compensation(&env), 0.);
    }

    use super::*;
    use crate::canvas::PhysicalCanvasRect;
    #[test]
    fn post_abi_and_device_stride_cover_each_independent_view() {
        assert_eq!(std::mem::size_of::<PostParams>(), 64);
        assert_eq!(std::mem::offset_of!(PostParams, canvas_centers), 48);
        for alignment in [1, 16, 32, 64, 256] {
            let stride = uniform_stride(alignment);
            assert!(stride >= 64 && stride.is_multiple_of(alignment));
        }
    }
    #[test]
    fn center_bounds_keep_nonzero_origin_clipping_and_single_pixel() {
        let mut params = PostParams::new(ProductionRendererConfig::default(), 100, 80);
        params.set_rect(
            PhysicalCanvasRect::new(90, 60, 50, 30)
                .clipped(100, 80)
                .unwrap(),
        );
        assert_eq!(params.canvas_centers, [90.5, 60.5, 99.5, 79.5]);
        params.set_rect(PhysicalCanvasRect::new(17, 29, 1, 1));
        assert_eq!(params.canvas_centers, [17.5, 29.5, 17.5, 29.5]);
    }
    #[test]
    fn default_mode_and_disabled_bloom_preserve_direct_post_choices() {
        let mut config = ProductionRendererConfig::default();
        assert_eq!(config.spatial_aa, SpatialAaMode::Disabled);
        config.bloom.enabled = false;
        assert_eq!(effective_bloom_intensity(config), 0.0);
        config.spatial_aa = SpatialAaMode::Fxaa;
        assert_eq!(config.sanitized().spatial_aa, SpatialAaMode::Fxaa);
    }
    #[test]
    fn independent_disabled_aa_still_uses_full64_and_no_render_writes_nothing() {
        use crate::{
            canvas::{RenderCanvasProfile, RenderCanvasRequest, RenderViewCamera},
            canvas_wgpu::camera::OrbitCamera,
        };
        let camera = OrbitCamera::default();
        let mut request = RenderCanvasRequest {
            auxiliary_outputs: Default::default(),
            id: "post-view".into(),
            rect: PhysicalCanvasRect::new(1, 2, 20, 20),
            profile: RenderCanvasProfile::Scene3D,
            clear_color: [0.0; 4],
            view_camera: None,
        };
        let config = ProductionRendererConfig::default();
        let legacy =
            FrameViewsPlan::plan(std::slice::from_ref(&request), [50, 50], &camera, u32::MAX)
                .unwrap();
        assert!(!PostProcessor::per_view(config, &legacy));
        assert_eq!(PostProcessor::staging_bytes(config, &legacy), 56);
        request.view_camera = Some(RenderViewCamera {
            visibility_distance: Default::default(),
            camera: camera.scene_camera(),
            cut_revision: 1,
        });
        let independent = FrameViewsPlan::plan(&[request], [50, 50], &camera, u32::MAX).unwrap();
        assert!(PostProcessor::per_view(config, &independent));
        assert_eq!(PostProcessor::staging_bytes(config, &independent), 72);
        let empty = FrameViewsPlan::plan(&[], [50, 50], &camera, u32::MAX).unwrap();
        assert_eq!(PostProcessor::staging_bytes(config, &empty), 0);
    }
}
