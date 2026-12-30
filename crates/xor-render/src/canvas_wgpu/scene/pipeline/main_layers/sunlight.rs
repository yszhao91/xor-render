//! 单采样、无纹理、无环境的不透明间接绘制。保留原布局、光栅掩码、原子发布与预算。
use super::super::{EnvironmentPipelineFlavor, ScenePipelines};
use super::{preparation::pipeline_layout, MainLayerDemand, MainLayerStage, SurfacePipelines};
use crate::canvas_wgpu::scene::{mesh::SceneBatch, visibility};
use crate::production::RenderAlphaMode;

fn study() -> String {
    if cfg!(debug_assertions) {
        std::env::var("XOR_RENDER_SUN_STUDY").unwrap_or_default()
    } else {
        String::new()
    }
}

impl ScenePipelines {
    pub(super) fn missing_sun(&self, d: MainLayerDemand) -> u8 {
        if self.visible.is_none()
            || !self.storage_instances
            || self.surface_sample_count() != 1
            || self.environment_flavor == EnvironmentPipelineFlavor::LegacyModes
            || !self.requests_untextured(d)
            || !super::untextured::narrow_vertices(true)
            || study() == "baseline"
            || (cfg!(debug_assertions)
                && [
                    "XOR_RENDER_SHADER_STUDY",
                    "XOR_RENDER_DIRECT_STUDY",
                    "XOR_RENDER_FULL_RECEIVER",
                ]
                .iter()
                .any(|k| std::env::var_os(k).is_some()))
        {
            return 0;
        }
        let ready = self.main_layers[0]
            .as_ref()
            .and_then(|f| f.sun.as_ref())
            .map_or(0, |v| v.prepared_mask());
        d.visible_surface_mask() & !ready
    }

    pub(in crate::canvas_wgpu::scene) fn sun_surface(
        &self,
        eligible: bool,
        batch: &SceneBatch,
        raster: u8,
    ) -> Option<&SurfacePipelines> {
        if !eligible
            || batch.material.surface.alpha_mode != RenderAlphaMode::Opaque
            || batch.material.surface.mask_coverage == xor_asset::MaterialMaskCoverage::AreaHash
            || !batch.default_optics()
            || !batch.material_key.untextured_builtin()
            || !batch.primitive.is_surface()
        {
            return None;
        }
        self.main_layers[0]
            .as_ref()?
            .sun
            .as_ref()
            .filter(|v| v.has_slot(raster))
    }
}

impl MainLayerStage {
    pub(super) fn sun_pipelines(
        &self,
        device: &wgpu::Device,
        p: &ScenePipelines,
        material: &wgpu::BindGroupLayout,
        lighting: &wgpu::BindGroupLayout,
    ) -> Option<SurfacePipelines> {
        if self.sun_slots == 0 {
            return None;
        }
        let source =
            super::untextured::compose(p.builtin_source.as_ref().unwrap().to_string(), true);
        let source = independent(source, &study());
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor opaque sunlight"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let draw = visibility::raster::draw_layout(device);
        let pl = pipeline_layout(device, p, 0, material, lighting, Some(&draw));
        Some(SurfacePipelines::for_layer(
            device,
            &shader,
            &pl,
            true,
            false,
            1,
            true,
            self.sun_slots,
        ))
    }
}

/// 入口在编译期独立。完整模块的其它入口不进入此 PSO 的调用图。
fn independent(mut source: String, experiment: &str) -> String {
    for name in ["vs_scene_visible", "fs_scene"] {
        let tag = format!("fn {name}(");
        assert_eq!(source.matches(&tag).count(), 1);
        source = source.replace(&tag, &format!("fn full_{name}("));
    }
    source.push('\n');
    source.push_str(include_str!("sunlight.wgsl"));
    if cfg!(debug_assertions) {
        match experiment {
            "matrix" | "position" | "object" | "vary" | "row" => diagnose(&mut source, experiment),
            _ => {}
        }
    }
    source
}

/// 只供固定输入的诊断。每档替换整个入口，避免运行期分支把完整程序寄存器压力带入对照。
fn diagnose(source: &mut String, mode: &str) {
    let vs = source.rfind("@vertex fn vs_scene_visible(").unwrap();
    let fs = source.rfind("@fragment fn fs_scene(").unwrap();
    let body = fs + source[fs..].find('{').unwrap() + 1;
    if mode == "row" {
        source.truncate(body);
        source.push_str("\n    return load_material_slot(input.row).base_color;\n}\n");
    } else if mode == "vary" {
        source.truncate(body);
        source.push_str("\n    return vec4f(input.color * input.normal.z + input.world * 0.01, f32(input.row | input.layers));\n}\n");
    } else {
        source.truncate(vs);
        source.push_str(
            "@vertex fn vs_scene_visible(vertex: BasicInput) -> @builtin(position) vec4f {\n",
        );
        if mode == "position" {
            source.push_str("return scene.view_projection * vec4f(vertex.position,1.0);\n");
        } else {
            source.push_str("let draw=visible_draw_refs[visible_base.x + vertex.instance_slot];\n");
            if mode == "matrix" {
                source.push_str("let t=object_transforms[draw_object_refs[draw].x]; return scene_position(mat4x4f(t.model_0,t.model_1,t.model_2,t.model_3),vertex.position,scene.view_projection).clip;\n");
            } else {
                source.push_str("let i=load_instance(expand_BasicInput(vertex),draw);if i.valid==0u || !main_visible(i.layers,i.shadow_flags,scene.light_counts.z){ return vec4f(2,2,2,1); }return scene_position(model_matrix(i),vertex.position,scene.view_projection).clip;\n");
            }
        }
        source.push_str("}\n@fragment fn fs_scene()->@location(0) vec4f{return vec4f(1.0);}\n");
    }
}

#[test]
fn independent_entries_compile_without_weather_or_tangents() {
    use crate::canvas_wgpu::scene::{alpha_coverage, fog, pipeline};
    let source = pipeline::shader_source_with_material_quality(
        true,
        true,
        false,
        crate::production::SpecularAaMode::Geometric,
    );
    let base = super::untextured::compose(
        fog::source::finalize(&alpha_coverage::source::compose(&source, true)),
        true,
    );
    for mode in ["", "matrix", "object", "position", "row", "vary"] {
        let shader = independent(base.clone(), mode);
        let entry = shader
            .rsplit_once("@vertex fn vs_scene_visible(")
            .unwrap()
            .1;
        for forbidden in [
            "weather_",
            "local_lighting(",
            "shadow_visibility(",
            ".tangent",
            "textureSample",
        ] {
            assert!(!entry.contains(forbidden));
        }
        let module = wgpu::naga::front::wgsl::parse_str(&shader).unwrap();
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
    }
}
