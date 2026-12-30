//! 视口裁剪与逐视口场景参数上传。
use super::{SceneParams, SceneRenderer};
use crate::canvas::RenderCanvasProfile;
#[cfg(test)]
use crate::canvas::RenderCanvasRequest;
use crate::canvas_wgpu::uploads::FrameUploads;
use crate::canvas_wgpu::views::FrameViewsPlan;
use rcmg_core::Mat4;

impl SceneRenderer {
    /// 保守的场景/Compute暂存余量加本批精确Post写入；最终prepare先于全部Copy。
    pub(in crate::canvas_wgpu) fn frame_uniform_staging_bytes(
        &self,
        views: &FrameViewsPlan,
    ) -> u64 {
        crate::canvas_wgpu::uploads::FRAME_UNIFORM_RESERVE
            + super::PostProcessor::staging_bytes(self.config, views)
    }
    /// 主图、两类阴影与M1实际深度共享本批已经固定的整数层掩码。
    pub(super) fn write_scene_params(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        views: &FrameViewsPlan,
        environment: &crate::canvas_scene::CanvasSceneEnvironment,
        simulation_time_seconds: f64,
    ) {
        let fog = super::fog::FogUniform::from_input(environment.fog.as_ref());
        let weather = atmosphere::WeatherUniform::new(environment, simulation_time_seconds);
        let solar_illuminance = if environment.atmosphere.is_some()
            && environment.mode != crate::canvas_scene::EnvironmentMode::Disabled
        {
            (atmosphere::WeatherUniform::incident_solar_lux(environment) / 10_000.).min(65_504.)
        } else {
            0.
        };
        self.view_uniforms.retain_copy(uploads);
        for (request, view) in views.requests().iter().zip(views.views()) {
            let weather = if view.profile == RenderCanvasProfile::Cad {
                Default::default()
            } else {
                weather
            };
            let slot = view.output_slot as usize;
            let (directional_direction, light_view_projection) =
                self.lighting.resolved_view_directional(view.camera);
            let eye = view.camera.eye();
            let depth = self.local_lighting.depths.get(slot).copied().flatten();
            let mut params = SceneParams {
                view_projection: columns(view.raster_camera().view_projection()),
                // CAD用完整逆VP解平面深度；Sky用去平移矩阵，避免远离原点时方向漂移。
                ray_reconstruction_matrix: columns(match view.profile {
                    crate::canvas::RenderCanvasProfile::Cad => {
                        view.raster_camera().inverse_view_projection()
                    }
                    _ if self.environment.mode()
                        != crate::canvas_scene::EnvironmentMode::Disabled =>
                    {
                        view.raster_camera().sky_inverse_ray_projection()
                    }
                    _ => Mat4::IDENTITY,
                }),
                fog_color_opacity: fog.color_opacity,
                fog_density_height: fog.density_height,
                fog_distance: [fog.distance[0], fog.distance[1]],
                sky_solar_illuminance: if view.profile == RenderCanvasProfile::Cad {
                    0.
                } else {
                    solar_illuminance
                },
                #[cfg(not(debug_assertions))]
                atmosphere_padding: 0.,
                #[cfg(debug_assertions)]
                atmosphere_padding: super::pipeline::shader_study::marker(
                    self.diagnostics.frame_index,
                ),
                light_view_projection: columns(light_view_projection),
                camera_position: [
                    eye.x,
                    eye.y,
                    eye.z,
                    f32::from(view.camera.is_orthographic()),
                ],
                directional_direction: super::parameters::DirectionalVector::new(
                    directional_direction,
                    self.lighting.directional_illumination_mask,
                ),
                directional_radiance: super::parameters::DirectionalVector::new(
                    weather.directional_radiance(
                        directional_direction,
                        self.lighting.directional_radiance,
                    ),
                    self.lighting.directional_shadow_caster_mask,
                ),
                local_positions_range: self.lighting.local_positions_range,
                local_directions_cone: self.lighting.local_directions_cone,
                local_radiance_kind: self.lighting.local_radiance_kind,
                local_illumination_masks: self.lighting.local_illumination_masks,
                light_counts: [
                    self.lighting.local_count,
                    self.local_lighting.table.rows.len() as u32,
                    view.cull_mask,
                    u32::from(!view.editor_interaction())
                        | (u32::from(
                            self.environment.mode()
                                == crate::canvas_scene::EnvironmentMode::Disabled,
                        ) << 1)
                        | (u32::from(view.profile == RenderCanvasProfile::Cad) << 2)
                        // 只抑制网格表现；bit0仍只表示禁用编辑交互，Gizmo位保持。
                        | (u32::from(!view.highlight_interactions()) << 3)
                        | (u32::from(self.pipelines.cloud_volume.is_some() && view.profile != RenderCanvasProfile::Cad) << 4)
                        | (u32::from(self.pipelines.shelter.is_some() && view.profile != RenderCanvasProfile::Cad) << 5)
                        | (u32::from(self.solar_field_active(views)) << 6),
                ],
                canvas_clear_color: request.clear_color,
                cluster_grid: self.light_grid(slot),
                depth_forward: depth.map_or([0.0; 4], |d| d.forward),
                depth_slice: depth.map_or([0.0; 4], |d| d.slice),
                depth_grid: depth.map_or([0; 4], |d| d.grid),
                viewport_origin: specular_viewport(self.config, view.profile, request.rect),
                viewport_rect: [
                    request.rect.x as f32,
                    request.rect.y as f32,
                    request.rect.width as f32,
                    request.rect.height as f32,
                ],
                weather,
                shader_frame: shader_frame(view.camera, simulation_time_seconds),
                shadow_params: [
                    if self.config.shadows_enabled()
                        && self.lighting.has_directional_shadow()
                        && (self.indirect_index_mode
                            != super::visibility::IndirectIndexMode::GlobalFirstInstance
                            || !self.mesh.indirect_runs.shadows.is_empty())
                    {
                        1.0
                    } else {
                        0.0
                    },
                    self.config.shadow_normal_bias,
                    self.config.shadow_quality.resolution() as f32,
                    0.0,
                ],
            };
            if view.profile != crate::canvas::RenderCanvasProfile::Cad
                && self.config.debug_view != crate::production::DebugViewMode::Lit
            {
                params.depth_grid[3] =
                    self.config.debug_view as u32 | ((self.config.tonemap as u32) << 3);
                params.shadow_params[3] = self.config.exposure_ev;
            }
            // 只有明确禁用环境的视图才可裁掉天气。此时 WeatherUniform::new 返回全零。
            self.view_uniforms.clear[slot] = params.canvas_clear_color;
            self.view_uniforms.sun_only[slot] = self.environment.mode()
                == crate::canvas_scene::EnvironmentMode::Disabled
                && environment.mode == crate::canvas_scene::EnvironmentMode::Disabled
                && params.light_counts[..2] == [0, 0]
                && params.shadow_params[0] == 0.0
                && params.depth_grid[3] == 0
                && (params.fog_density_height[0] <= 0.0 || params.fog_color_opacity[3] <= 0.0);
            uploads.write(
                encoder,
                self.view_uniforms.buffer(),
                u64::from(self.view_uniforms.offset(view.output_slot)),
                bytemuck::bytes_of(&params),
            );
        }
    }
}

/// 原Host已准入的时间只在Uniform边界转f32；投影类型不改变相机前向语义。
fn shader_frame(camera: crate::canvas_wgpu::views::ViewCamera, seconds: f64) -> [f32; 4] {
    let (_, forward, _) = camera.light_depth_camera();
    [seconds as f32, forward[0], forward[1], forward[2]]
}

#[cfg(test)]
pub(super) fn clipped_requests(
    requests: &[RenderCanvasRequest],
    width: u32,
    height: u32,
) -> Vec<RenderCanvasRequest> {
    requests
        .iter()
        .filter(|request| {
            matches!(
                request.profile,
                RenderCanvasProfile::Scene3D | RenderCanvasProfile::Game | RenderCanvasProfile::Cad
            )
        })
        .filter_map(|request| {
            request.rect.clipped(width, height).map(|rect| {
                let mut request = request.clone();
                request.rect = rect;
                request
            })
        })
        .take(super::MAX_VIEWPORTS)
        .collect()
}

pub(super) fn columns(matrix: Mat4) -> [[f32; 4]; 4] {
    [
        matrix.x_axis.to_array(),
        matrix.y_axis.to_array(),
        matrix.z_axis.to_array(),
        matrix.w_axis.to_array(),
    ]
}

/// xy仍为真实裁剪视口定位；zw消费唯一预设，精密CAD与关闭模式严格写零。
fn specular_viewport(
    config: crate::production::ProductionRendererConfig,
    profile: crate::canvas::RenderCanvasProfile,
    rect: crate::canvas::PhysicalCanvasRect,
) -> [f32; 4] {
    let settings = if config.specular_aa != crate::production::SpecularAaMode::Disabled
        && matches!(
            profile,
            crate::canvas::RenderCanvasProfile::Scene3D | crate::canvas::RenderCanvasProfile::Game
        ) {
        config.specular_aa_settings.values()
    } else {
        [0.0; 2]
    };
    [rect.x as f32, rect.y as f32, settings[0], settings[1]]
}

pub(super) mod atmosphere;
#[cfg(test)]
mod context_tests;
#[cfg(test)]
mod specular_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::PhysicalCanvasRect;

    #[test]
    fn cad_canvas_requests_reach_the_production_renderer() {
        let request = RenderCanvasRequest {
            auxiliary_outputs: Default::default(),
            view_camera: None,
            id: "cad-viewport".to_string(),
            rect: PhysicalCanvasRect::new(12, 24, 640, 480),
            profile: RenderCanvasProfile::Cad,
            clear_color: [0.0, 0.0, 0.0, 1.0],
        };

        let clipped = clipped_requests(std::slice::from_ref(&request), 1280, 720);

        assert_eq!(clipped, vec![request]);
    }
}
