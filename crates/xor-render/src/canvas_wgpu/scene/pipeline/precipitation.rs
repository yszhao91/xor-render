//! 相机附近的世界空间雨雪粒子。每类使用一个固定网格，不分配逐滴 CPU 实体。
use super::{super::SceneRenderer, bindings, passes, ScenePipelines};
use crate::canvas_scene::CanvasSceneEnvironment;
use crate::production::RenderWorkStats;

// 与着色器共享 16 × 8 × 16 个格子，雨雪各自保留稳定的实例号。
const CELLS: u32 = 16 * 8 * 16;
const RAIN_INSTANCES: u32 = 4 * CELLS;
const SNOW_INSTANCES: u32 = 2 * CELLS;

#[derive(Clone, Copy, Default)]
pub(in crate::canvas_wgpu::scene) struct PrecipitationDraw {
    rain: bool,
    snow: bool,
}

impl PrecipitationDraw {
    fn instances(self) -> std::ops::Range<u32> {
        match (self.rain, self.snow) {
            (true, true) => 0..RAIN_INSTANCES + SNOW_INSTANCES,
            (true, false) => 0..RAIN_INSTANCES,
            (false, true) => RAIN_INSTANCES..RAIN_INSTANCES + SNOW_INSTANCES,
            (false, false) => 0..0,
        }
    }
}

fn source() -> String {
    [
        include_str!("../shaders/scene_uniform.wgsl"),
        include_str!("../shaders/hdr_units.wgsl"),
        include_str!("../shelter/stub.wgsl"),
        include_str!("../shaders/precipitation.wgsl"),
    ]
    .join("\n")
}

impl PrecipitationDraw {
    pub(in crate::canvas_wgpu::scene) fn from_environment(
        environment: &CanvasSceneEnvironment,
    ) -> Self {
        if environment.mode == crate::canvas_scene::EnvironmentMode::Disabled {
            return Self::default();
        }
        environment
            .atmosphere
            .as_ref()
            .map_or_else(Self::default, |s| Self {
                rain: s.rain > 0.,
                snow: s.snow > 0.,
            })
    }
}

impl ScenePipelines {
    // 仅由联合程序预算准入后的验证阶段调用。失败候选不会替换已发布程序。
    pub(in crate::canvas_wgpu::scene) fn create_precipitation(
        &self,
        device: &wgpu::Device,
        coverage: bool,
    ) -> wgpu::RenderPipeline {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor world precipitation"),
            source: wgpu::ShaderSource::Wgsl(
                super::super::shelter::compose(source(), &device.limits()).into(),
            ),
        });
        let layout = bindings::layout(
            device,
            "Xor precipitation view layout",
            &[&self.uniform_layout],
        );
        let (entry, format, blend) = if coverage {
            (
                "fs_precipitation_coverage",
                wgpu::TextureFormat::R8Unorm,
                None,
            )
        } else {
            (
                "fs_precipitation",
                super::super::targets::HDR_FORMAT,
                Some(wgpu::BlendState::ALPHA_BLENDING),
            )
        };
        passes::render_pipeline(
            device,
            "Xor rain and snow",
            &shader,
            &layout,
            "vs_precipitation",
            Some(entry),
            &[],
            Some(format),
            Some(passes::camera_depth_state(false)),
            wgpu::PrimitiveState::default(),
            None,
            blend,
            self.surface_sample_count(),
        )
    }
}

impl SceneRenderer {
    /// 晴天预报将进入降水时与其他程序共同预热；无实际场景视图或关闭天气时不计费。
    pub(in crate::canvas_wgpu) fn precipitation_demand(
        environment: &CanvasSceneEnvironment,
        views: &crate::canvas_wgpu::views::FrameViewsPlan,
    ) -> bool {
        environment.mode != crate::canvas_scene::EnvironmentMode::Disabled
            && (!PrecipitationDraw::from_environment(environment)
                .instances()
                .is_empty()
                || environment.weather.as_ref().is_some_and(|w| {
                    w.transition_seconds > 0. && (w.to.rain > 0. || w.to.snow > 0.)
                }))
            && views
                .views()
                .iter()
                .any(|v| v.profile != crate::canvas::RenderCanvasProfile::Cad)
    }

    pub(in crate::canvas_wgpu::scene) fn draw_precipitation<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        slot: u32,
        draw: PrecipitationDraw,
        coverage: bool,
    ) -> RenderWorkStats {
        let instances = draw.instances();
        if instances.is_empty() {
            return RenderWorkStats::default();
        }
        let count = u64::from(instances.end - instances.start);
        pass.set_pipeline(
            (if coverage {
                &self.pipelines.precipitation_coverage
            } else {
                &self.pipelines.precipitation
            })
            .as_ref()
            .expect("已准备当前降水管线"),
        );
        pass.set_bind_group(
            0,
            self.light_binding(slot as usize).gpu(),
            &[self.view_uniforms.offset(slot)],
        );
        pass.draw(0..6, instances);
        RenderWorkStats {
            draw_calls: 1,
            pipeline_bind_calls: 1,
            resource_bind_calls: 1,
            submitted_instances: count,
            submitted_triangles: count * 2,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dry_frame_has_no_draw_and_snow_keeps_its_particle_ids() {
        assert!(PrecipitationDraw::default().instances().is_empty());
        assert_eq!(
            PrecipitationDraw {
                rain: false,
                snow: true
            }
            .instances(),
            RAIN_INSTANCES..RAIN_INSTANCES + SNOW_INSTANCES
        );
        let module = wgpu::naga::front::wgsl::parse_str(&source()).unwrap();
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
    }
}
