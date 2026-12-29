//! 表面光照拆成不受屏幕遮蔽影响的截距和随遮蔽线性变化的系数。
//! 两者保持线性 f32，只有最后合成时才限制 HDR 上界。
use super::{environment::EnvironmentPipelineFlavor, pipeline, targets, ScenePipelines};
use crate::{
    canvas::CanvasAuxiliaryOutputs,
    production::{ProductionRendererConfig, ScreenAoMode},
};
#[cfg(debug_assertions)]
mod diagnostics;
mod reuse;
mod source;
mod wet;
pub(super) use reuse::surface;
mod visible;
pub(super) use source::{compose, move_lights};
pub(super) use visible::producer as visible_producer;
#[cfg(test)]
pub(super) use visible::receiver as visible_receiver;

/// 同版对照只改变计算调度，控制页的写时复制与渲染模式无关。
pub(super) fn shared_terrain() -> bool {
    matches!(
        std::env::var("XOR_RENDER_TERRAIN_PLAN").as_deref(),
        Ok("pages" | "static")
    )
}

pub(super) fn scheduled_frame() -> bool {
    std::env::var("XOR_RENDER_TERRAIN_PLAN").as_deref() == Ok("pages")
}

/// 仅在冷启动选择同精度着色器调度。窗口和离屏使用同一生成器，独立于查询特性。
pub(super) fn specialized_wind() -> bool {
    std::env::var_os("XOR_RENDER_OPAQUE_WIND").is_some_and(|v| v == "1")
}

#[cfg_attr(test, derive(Clone))]
pub(super) struct Program {
    pub(super) replay: Option<super::surface_outputs::replay::Kernel>,
    pub(super) deferred: bool,
    /// 仅在完整单采样表面上让时域读取原生运动与预测深度。
    pub(super) direct_history: bool,
    /// 单次光栅对照只省去不透明风动的位置预写。
    pub(super) once: bool,
    pub(super) covered: bool,
    /// 位置预写与索引复用分别开关，以便同一程序单变量对照。
    pub(super) position_depth: bool,
    pub(super) depth_stream: bool,
    pub(super) packed: bool,
    pub(super) final_receiver: bool,
    /// 同一 lean 流上独立切换，避免把不同版本的耗时归给单项。
    pub(super) late_material: bool,
    pub(super) reuse_exposure: bool,
    pub(super) wet_receiver: bool,
    pub(super) compact_wind: bool,
    pub(super) paired_indirect: bool,
    pub(super) layer_windows: bool,
    /// 同一设备只固定一种实验路径。对照仅写可见身份，实验组再按身份拒绝被遮片元。
    pub(super) wind_ids: bool,
    pub(super) filter_wind: bool,
    pub(super) count_wind: bool,
    pub(super) wind_inputs: Option<wgpu::BindGroupLayout>,
    pub(super) reuse_groups: bool,
    pub(super) lighting: wgpu::BindGroupLayout,
    layout: wgpu::BindGroupLayout,
    pub(super) resolve: wgpu::RenderPipeline,
}

pub(super) fn active(p: &ScenePipelines, o: CanvasAuxiliaryOutputs, taa: bool) -> bool {
    p.split.is_some() && o.normal_roughness && o.motion_vectors && o.object_id && taa
}
pub(super) fn deferred(p: &ScenePipelines, o: CanvasAuxiliaryOutputs, taa: bool) -> bool {
    active(p, o, taa) && p.split.as_ref().is_some_and(|p| p.deferred)
}
/// 同一份空域布局同时决定解析 PSO 和物理账本。深度与身份仍由原解析通道处理。
pub(super) fn direct_history(p: &ScenePipelines, o: CanvasAuxiliaryOutputs, taa: bool) -> bool {
    o.depth
        && deferred(p, o, taa)
        && p.surface_sample_count() == 1
        && p.split
            .as_ref()
            .is_some_and(|program| program.direct_history)
}
impl Program {
    pub(super) fn new(
        device: &wgpu::Device,
        c: ProductionRendererConfig,
        flavor: EnvironmentPipelineFlavor,
        view_layout: &wgpu::BindGroupLayout,
        source: &str,
    ) -> Option<Self> {
        let l = device.limits();
        let mode = std::env::var("XOR_RENDER_SPLIT_LIGHT");
        // 两种实验沿用同一深度、分层投影和时域流。双附件直接写光照系数，不进入延后解码。
        let spans = mode.as_deref() == Ok("vb-spans");
        let once = mode.as_deref() == Ok("lean-once");
        let wet_receiver = mode.as_deref() == Ok("lean-frame");
        let mode = if once || wet_receiver {
            Ok(String::from("lean-all"))
        } else {
            mode
        };
        let replay = spans || mode.as_deref() == Ok("vb-dynamic");
        if replay
            && !device.features().contains(
                wgpu::Features::INDIRECT_FIRST_INSTANCE | wgpu::Features::MULTI_DRAW_INDIRECT_COUNT,
            )
        {
            return None;
        }
        let fused = mode.as_deref() == Ok("lean-fused");
        let reuse_exposure = mode.as_deref() == Ok("lean-share");
        let compact_wind =
            reuse_exposure || matches!(mode.as_deref(), Ok("lean-wind" | "lean-all"));
        let late_material =
            replay || reuse_exposure || matches!(mode.as_deref(), Ok("lean-light" | "lean-all"));
        let paired_indirect = replay
            || fused
            || reuse_exposure
            || matches!(mode.as_deref(), Ok("lean-rays" | "lean-all"));
        let layer_windows = replay
            || fused
            || reuse_exposure
            || matches!(mode.as_deref(), Ok("lean-shadow" | "lean-all"));
        let mode = if compact_wind || late_material || paired_indirect || layer_windows {
            Ok(String::from("lean"))
        } else {
            mode
        };
        let packed = mode.as_deref() == Ok("packed");
        let position_depth = packed || matches!(mode.as_deref(), Ok("lean-base" | "lean"));
        let depth_stream = packed || matches!(mode.as_deref(), Ok("lean" | "vb-stream"));
        let covered = !replay && (position_depth || mode.as_deref() == Ok("covered"));
        let reuse_groups = position_depth || matches!(mode.as_deref(), Ok("vb-cpu" | "final-cpu"));
        let filter_wind = replay || matches!(mode.as_deref(), Ok("vb" | "vb-cpu"));
        let count_wind = cfg!(debug_assertions)
            && filter_wind
            && std::env::var("XOR_RENDER_RASTER_STATS").as_deref() == Ok("1");
        let wind_ids = filter_wind || matches!(mode.as_deref(), Ok("vb-depth" | "vb-stream"));
        if wind_ids
            && (!device.features().contains(wgpu::Features::PRIMITIVE_INDEX)
                || l.max_sampled_textures_per_shader_stage < 32)
        {
            return None;
        }
        let final_receiver = (position_depth && !fused)
            || wind_ids
            || matches!(mode.as_deref(), Ok("final" | "final-cpu"));
        let deferred = match mode.as_deref() {
            Ok("lean") if fused => false,
            Ok("1" | "covered") => false,
            Ok(
                "visible" | "final" | "lean-base" | "lean" | "packed" | "vb-stream" | "vb-depth"
                | "vb" | "vb-cpu" | "final-cpu",
            ) if l.max_color_attachments >= 8 && l.max_color_attachment_bytes_per_sample >= 88 => {
                true
            }
            _ => return None,
        };
        if c.screen_ao != ScreenAoMode::Ssao
            || c.scene_msaa.sample_count() != 1
            || flavor != EnvironmentPipelineFlavor::FullBindings
            || !super::instance_binding::storage_instances(device)
            || !super::surface_memo::capable(&l)
            || super::surface_memo::supported(&l)
            || l.max_bind_groups < 5
            || l.max_dynamic_uniform_buffers_per_pipeline_layout < 5
        {
            return None;
        }
        let lighting = pipeline::lighting_layout::lighting_layout_with_effects(
            device,
            flavor,
            c.uses_shadow_cascades(),
            false,
            true,
        );
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Xor opaque radiance inputs"),
            entries: &(0..if deferred { 5 } else { 3 })
                .map(|binding| wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                })
                .collect::<Vec<_>>(),
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor opaque radiance resolve"),
            source: wgpu::ShaderSource::Wgsl(if deferred {
                {
                    let shader = visible::receiver(source, &l, final_receiver, late_material);
                    if wet_receiver {
                        wet::receiver(shader)
                    } else if reuse_exposure {
                        reuse::receiver(shader)
                    } else {
                        shader
                    }
                }
                .into()
            } else {
                concat!(
                    include_str!("shaders/hdr_units.wgsl"),
                    "\n",
                    include_str!("split_light/resolve.wgsl")
                )
                .into()
            }),
        });
        let full = [Some(view_layout), Some(&layout), Some(&lighting)];
        let short = [Some(&layout)];
        let pso = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Xor opaque radiance layout"),
            bind_group_layouts: if deferred { &full } else { &short },
            immediate_size: 0,
        });
        let mut depth = pipeline::passes::camera_depth_state(true);
        depth.depth_compare = Some(wgpu::CompareFunction::Always);
        let resolve = pipeline::passes::render_pipeline(
            device,
            "Xor opaque radiance resolve",
            &module,
            &pso,
            "vs_resolve",
            Some("fs_resolve"),
            &[],
            Some(targets::HDR_FORMAT),
            Some(depth),
            Default::default(),
            None,
            None,
            1,
        );
        Some(Self {
            replay: replay.then(|| super::surface_outputs::replay::Kernel::new(device, spans)),
            once,
            direct_history: deferred
                && late_material
                && matches!(
                    std::env::var("XOR_RENDER_SURFACE_FLOW").as_deref(),
                    Ok("direct" | "local" | "full")
                ),
            deferred,
            covered,
            position_depth,
            packed,
            depth_stream,
            final_receiver,
            late_material,
            reuse_exposure,
            wet_receiver,
            compact_wind,
            paired_indirect,
            layer_windows,
            wind_ids,
            filter_wind,
            count_wind,
            wind_inputs: filter_wind
                .then(|| super::surface_outputs::create_with_wind(device, count_wind)),
            reuse_groups,
            lighting,
            layout,
            resolve,
        })
    }

    pub(super) fn bind(
        &self,
        d: &wgpu::Device,
        t: &targets::FrameTargets,
    ) -> Option<wgpu::BindGroup> {
        let [fixed, indirect] = t.auxiliary.as_ref()?.split()?;
        let ao = t
            .screen_ao_allocation(targets::AttachmentRole::ScreenAoFiltered)?
            .view();
        let extra = t.auxiliary.as_ref()?.deferred();
        assert_eq!(extra.is_some(), self.deferred);
        Some(
            d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Xor opaque radiance and filtered AO"),
                layout: &self.layout,
                entries: &[fixed, indirect, ao]
                    .into_iter()
                    .chain(extra.into_iter().flatten())
                    .enumerate()
                    .map(|(i, view)| wgpu::BindGroupEntry {
                        binding: i as u32,
                        resource: wgpu::BindingResource::TextureView(view),
                    })
                    .collect::<Vec<_>>(),
            }),
        )
    }
}
