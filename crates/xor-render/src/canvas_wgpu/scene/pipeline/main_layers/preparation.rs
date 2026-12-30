//! 有限配方先整体准入，再checked创建并整体发布；没有Draw期间PSO expect补建。
use super::super::{bindings::layout, EnvironmentPipelineFlavor, ScenePipelines};
use super::*;
use crate::canvas_wgpu::CanvasRenderError;
impl ScenePipelines {
    pub(in crate::canvas_wgpu::scene) fn publish_main_layers(
        &mut self,
        c: Option<MainLayerCandidate>,
    ) {
        if let Some(c) = c {
            for (slot, part) in self.main_layers.iter_mut().zip(c.0) {
                match part {
                    Some(MainLayerPart::Family(f)) => {
                        assert!(slot.is_none());
                        *slot = Some(f);
                    }
                    Some(MainLayerPart::Slots(neutral, parts, depth)) => {
                        let f = slot.as_mut().unwrap();
                        if depth.is_some() {
                            debug_assert!(f.depth_only.is_none());
                            f.depth_only = depth;
                        }
                        let [direct, visible, sun] = *parts;
                        if let Some(v) = sun {
                            if let Some(old) = &mut f.sun[usize::from(neutral)] {
                                old.publish_missing(v);
                            } else {
                                f.sun[usize::from(neutral)] = Some(v);
                            }
                        }
                        if let Some(v) = direct {
                            f.surface.publish_missing(v);
                        }
                        if let Some(v) = visible {
                            f.visible.as_mut().unwrap().publish_missing(v);
                        }
                    }
                    Some(MainLayerPart::Blend(b)) => slot.as_mut().unwrap().transparent = Some(*b),
                    None => {}
                }
            }
        }
    }
    pub(in crate::canvas_wgpu::scene) fn stage_main_layers(
        &self,
        device: &wgpu::Device,
        d: MainLayerDemand,
    ) -> Result<Option<MainLayerStage>, CanvasRenderError> {
        if d.sheen && self.environment_flavor == EnvironmentPipelineFlavor::LegacyModes {
            return Err(CanvasRenderError::InvalidSceneInstance {
                object_id: "__xor_sheen_capabilities".into(),
                reason: "实际Sheen层需要同kernel能量表，当前Legacy设备无合法环境bank",
            });
        }
        let mut new = [false; 512];
        let mut blend = [false; 512];
        for k in 8..512 {
            if !d.families[k] {
                continue;
            }
            self.validate_main_layer_limits(&device.limits(), k)?;
            new[k] = self.main_layers[k].is_none();
            blend[k] = d.blend[k]
                && self.main_layers[k]
                    .as_ref()
                    .is_none_or(|f| f.transparent.is_none());
        }
        let basic_slots = self.missing_basic(d);
        let sun_slots = self.missing_sun(d);
        let basic_depth = self.visible.is_some()
            && self.requests_untextured(d)
            && (d.depth_runs
                || (cfg!(debug_assertions)
                    && std::env::var_os("XOR_RENDER_PRELOAD_ROUTES").is_some())
                || (cfg!(debug_assertions)
                    && std::env::var_os("XOR_RENDER_EAGER_BASIC").is_some_and(|v| v == "1")))
            && self.main_layers[0]
                .as_ref()
                .is_none_or(|f| f.depth_only.is_none());
        let untextured = basic_depth || basic_slots != [0; 2] || sun_slots != 0;
        Ok(
            (untextured || new.iter().chain(&blend).any(|v| *v)).then_some(MainLayerStage {
                new,
                blend,
                visible: self.visible.is_some(),
                legacy: self.environment_flavor == EnvironmentPipelineFlavor::LegacyModes,
                basic_slots,
                sun_slots,
                neutral_rgb: d.neutral_rgb,
                basic_depth,
            }),
        )
    }
}
impl MainLayerStage {
    pub(in crate::canvas_wgpu::scene) fn prepare(
        self,
        device: &wgpu::Device,
        p: &ScenePipelines,
    ) -> MainLayerCandidate {
        MainLayerCandidate(std::array::from_fn(|k| {
            if !self.new[k] && !self.blend[k] {
                return None;
            }
            if !self.new[k] {
                let f = p.main_layers[k].as_ref().unwrap();
                let pl =
                    pipeline_layout(device, p, k, &f.material_layout, &f.lighting_layout, None);
                return Some(MainLayerPart::Blend(Box::new(TransparentPipelines::new(
                    device,
                    &f.shader,
                    &pl,
                    self.legacy,
                    p.surface_sample_count(),
                ))));
            }
            let basic =
                k == 0 && super::untextured::narrow_vertices(p.specializes_default_optics());
            if k == 0 {
                if let Some(f) = p.main_layers[0].as_ref() {
                    // 只编译新增槽。管线布局借用已发布资源，未获准的槽在绘制端仍走完整通用材质。
                    let slots = std::array::from_fn(|index| {
                        if index == 2 {
                            return self.sun_pipelines(
                                device,
                                p,
                                &f.material_layout,
                                &f.lighting_layout,
                            );
                        }
                        let mask = self.basic_slots[index];
                        if mask == 0 {
                            return None;
                        }
                        let draw = (index == 1).then(|| {
                            crate::canvas_wgpu::scene::visibility::raster::draw_layout(device)
                        });
                        let pl = pipeline_layout(
                            device,
                            p,
                            0,
                            &f.material_layout,
                            &f.lighting_layout,
                            draw.as_ref(),
                        );
                        Some(SurfacePipelines::for_layer(
                            device,
                            &f.shader,
                            &pl,
                            index == 1,
                            self.legacy,
                            p.surface_sample_count(),
                            basic,
                            mask,
                        ))
                    });
                    let depth = self
                        .basic_depth
                        .then(|| super::cluster::append(device, p, f, basic));
                    return Some(MainLayerPart::Slots(
                        self.neutral_rgb,
                        Box::new(slots),
                        depth,
                    ));
                }
            }
            let source = if k == 0 {
                super::untextured::compose(
                    p.builtin_source
                        .as_ref()
                        .expect("标准内建源已获准")
                        .to_string(),
                    p.specializes_default_optics(),
                )
            } else {
                let source = super::super::source_surface_layers::compose_with_lightmaps(
                    p.storage_instances,
                    !self.legacy,
                    p.shadow_cascades,
                    p.material_quality,
                    (k & 7) as u8,
                    k & 8 != 0,
                    k & 16 != 0,
                    k & 32 != 0,
                    k & 64 != 0,
                    k & 128 != 0,
                );
                let source = if k & 256 != 0 {
                    super::super::super::wind::shader::compose(source)
                } else {
                    source
                };
                crate::canvas_wgpu::scene::pipeline::sampled_pbr::source(
                    device,
                    &crate::canvas_wgpu::scene::fog::source::finalize(&source),
                    p.scene_msaa,
                )
            };
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(if k == 0 {
                    "Xor untextured builtin main family"
                } else {
                    "Xor anisotropy/sheeen/actualAO main family"
                }),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            });
            let material_layout = bindings::material_layout(
                device,
                p.material_quality == crate::production::SpecularAaMode::GeometricAndTexture,
                k,
            );
            let lighting_layout =
                super::super::lighting_layout::lighting_layout_with_reflection_probes(
                    device,
                    p.environment_flavor,
                    p.shadow_cascades,
                    k & 8 != 0,
                    k & 16 != 0,
                    k & 32 != 0,
                    k & 64 != 0,
                );
            let pl = pipeline_layout(device, p, k, &material_layout, &lighting_layout, None);
            let surface = SurfacePipelines::for_layer(
                device,
                &shader,
                &pl,
                false,
                self.legacy,
                p.surface_sample_count(),
                basic,
                if k == 0 { self.basic_slots[0] } else { 15 },
            );
            let mut depth_only = None;
            let visible = (self.visible && k & 4 == 0).then(|| {
                let draw = crate::canvas_wgpu::scene::visibility::raster::draw_layout(device);
                let pl = pipeline_layout(
                    device,
                    p,
                    k,
                    &material_layout,
                    &lighting_layout,
                    Some(&draw),
                );
                if k == 0 && self.basic_depth {
                    depth_only = Some(super::cluster::create(device, p, &shader, &pl, basic));
                }
                SurfacePipelines::for_layer(
                    device,
                    &shader,
                    &pl,
                    true,
                    self.legacy,
                    p.surface_sample_count(),
                    basic,
                    if k == 0 { self.basic_slots[1] } else { 15 },
                )
            });
            let transparent = self.blend[k].then(|| {
                TransparentPipelines::new(
                    device,
                    &shader,
                    &pl,
                    self.legacy,
                    p.surface_sample_count(),
                )
            });
            Some(MainLayerPart::Family(Box::new(MainLayerFamily {
                shader,
                depth_only,
                sun: std::array::from_fn(|idx| {
                    if k != 0 || idx != usize::from(self.neutral_rgb) {
                        return None;
                    }
                    self.sun_pipelines(device, p, &material_layout, &lighting_layout)
                }),
                material_layout,
                lighting_layout,
                surface,
                visible,
                transparent,
            })))
        }))
    }
}
pub(in crate::canvas_wgpu::scene::pipeline) fn pipeline_layout(
    device: &wgpu::Device,
    p: &ScenePipelines,
    k: usize,
    material: &wgpu::BindGroupLayout,
    lighting: &wgpu::BindGroupLayout,
    draw: Option<&wgpu::BindGroupLayout>,
) -> wgpu::PipelineLayout {
    let background = (k & 4 != 0).then(|| super::super::glass::bindings::background_layout(device));
    let fourth = background.as_ref().or(draw);
    let wind_layout =
        (k & 256 != 0).then(|| super::super::bindings::uniform_layout_with_wind(device, true));
    let mut groups = vec![
        wind_layout.as_ref().unwrap_or(&p.uniform_layout),
        material,
        lighting,
    ];
    groups.extend(fourth);
    layout(device, "Xor joint surface-layers main layout", &groups)
}
