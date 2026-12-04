//! 原连续种子资源装配；临时数据立即移回同一SceneRenderer，不形成缓存/账本。
use crate::canvas_wgpu::{
    initialization::timing::CreationTiming,
    resource_budget::ResourceLease,
    scene::{self, gpu_timing, ScenePipelines},
};
use crate::production::{CompiledProductionGraph, ProductionRendererConfig};

pub(super) struct SceneResources {
    pub(super) environment: scene::environment::EnvironmentState,
    pub(super) view_uniforms: scene::view_uniforms::ViewUniforms,
    pub(super) instance_buffers: scene::instance_buffers::InstanceBuffers,
    pub(super) uniform_bind_group: scene::instance_binding::SceneBindGroup,
    pub(super) graph: CompiledProductionGraph,
    pub(super) local_lights_enabled: bool,
    pub(super) gpu_timer: gpu_timing::GpuFrameTimer,
    pub(super) upload_gpu_timer: gpu_timing::GpuFrameTimer,
    pub(super) gpu_timestamps: bool,
    pub(super) shadow_sampler: wgpu::Sampler,
}

impl SceneResources {
    // 原连续资源装配的参数与已准入三标志机械转移，不另建常驻上下文。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn create(
        device: &wgpu::Device,
        config: ProductionRendererConfig,
        pipelines: &ScenePipelines,
        environment_capabilities: scene::environment::EnvironmentCapabilities,
        layout: scene::view_uniforms::ViewUniformLayout,
        scene_lease: ResourceLease,
        resolved_features: [bool; 3],
        timing: &mut CreationTiming,
    ) -> Self {
        let [visibility_enabled, lod_enabled, spatial_enabled] = resolved_features;
        let environment_budget = crate::canvas_wgpu::resource_budget::ResourceBudget::with_initial(
            config.environment_budget_bytes,
            0,
        )
        .0;
        let environment = CreationTiming::factory(
            Some(&mut *timing),
            "scene_total",
            "scene_resources",
            "resource_factory",
            "environment_state",
            || {
                scene::environment::EnvironmentState::new_with_policy(
                    environment_capabilities,
                    environment_budget,
                    config.environment_max_evaluations,
                    config.environment_update_policy,
                )
            },
        );
        let view_uniforms = CreationTiming::factory(
            Some(&mut *timing),
            "scene_total",
            "scene_resources",
            "resource_factory",
            "view_uniforms",
            || scene::view_uniforms::ViewUniforms::new(device, layout, scene_lease),
        );
        let instance_buffers = CreationTiming::factory(
            Some(&mut *timing),
            "scene_total",
            "scene_resources",
            "resource_factory",
            "instance_buffers",
            || {
                scene::instance_buffers::InstanceBuffers::new(
                    device,
                    pipelines.storage_instances,
                    visibility_enabled,
                    config.scene_table_budget_bytes,
                )
            },
        );
        let uniform_bind_group = CreationTiming::factory(
            Some(&mut *timing),
            "scene_total",
            "scene_resources",
            "resource_factory",
            "scene_binding",
            || {
                scene::instance_binding::scene_bind_group(
                    device,
                    pipelines,
                    &view_uniforms,
                    &instance_buffers,
                )
            },
        );
        let mut graph_config = config;
        graph_config.gpu_visibility = visibility_enabled && !lod_enabled;
        graph_config.gpu_spatial_visibility = spatial_enabled;
        let local_lights_enabled = config.gpu_local_lights
            && pipelines.storage_instances
            && scene::light_clusters::supported(device);
        CreationTiming::factory_branch(Some(&mut *timing), "local_lights", local_lights_enabled);
        graph_config.gpu_local_lights = local_lights_enabled;
        let graph = CreationTiming::factory(
            Some(&mut *timing),
            "scene_total",
            "scene_resources",
            "cpu_graph",
            "graph",
            || CompiledProductionGraph::compile(graph_config),
        )
        .expect("默认生产渲染配置必须能编译为有效帧图");
        let gpu_timer = CreationTiming::factory(
            Some(&mut *timing),
            "scene_total",
            "scene_resources",
            "resource_factory",
            "frame_timer",
            || gpu_timing::GpuFrameTimer::new(device),
        );
        let upload_gpu_timer = CreationTiming::factory(
            Some(&mut *timing),
            "scene_total",
            "scene_resources",
            "resource_factory",
            "upload_timer",
            || gpu_timing::GpuFrameTimer::new_in_timeline(device, gpu_timer.timeline_domain()),
        );
        let gpu_timestamps = gpu_timer.is_supported();
        let shadow_sampler = CreationTiming::factory(
            Some(&mut *timing),
            "scene_total",
            "scene_resources",
            "resource_factory",
            "shadow_sampler",
            || {
                device.create_sampler(&wgpu::SamplerDescriptor {
                    label: Some("Xor production shadow comparison sampler"),
                    address_mode_u: wgpu::AddressMode::ClampToEdge,
                    address_mode_v: wgpu::AddressMode::ClampToEdge,
                    compare: Some(wgpu::CompareFunction::LessEqual),
                    mag_filter: wgpu::FilterMode::Linear,
                    min_filter: wgpu::FilterMode::Linear,
                    ..Default::default()
                })
            },
        );
        Self {
            environment,
            view_uniforms,
            instance_buffers,
            uniform_bind_group,
            graph,
            local_lights_enabled,
            gpu_timer,
            upload_gpu_timer,
            gpu_timestamps,
            shadow_sampler,
        }
    }
}
