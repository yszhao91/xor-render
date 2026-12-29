//! 将真实高度组接到两个宿主入口并通过 WGSL 校验。弱设备必须保留完整图求值。
use super::*;
use crate::canvas_wgpu::scene::{pipeline, surface_memo, surface_outputs};
pub(super) fn validate_pair(recipe: &xor_asset::TerrainMaterialRecipe) {
    let p = xor_asset::CompiledMaterialProgram::from_graph(
        xor_asset::shared_material_graph_program(Arc::new(recipe.graph().unwrap())).unwrap(),
    );
    let quality = crate::production::SpecularAaMode::GeometricAndTexture;
    let limits = wgpu::Limits {
        max_color_attachments: 7,
        max_color_attachment_bytes_per_sample: 72,
        max_sampled_textures_per_shader_stage: 32,
        ..Default::default()
    };
    assert!(surface_memo::eligible(&p));
    assert!(surface_memo::capable(&limits));
    let main =
        pipeline::test_author_family_source(true, true, true, quality, 0, false, true, false);
    let main = generate_one(&p, ProgramConsumer::Main, 7)
        .unwrap()
        .apply(main, ProgramConsumer::Main, true)
        .unwrap();
    assert_eq!(
        surface_memo::link_receiver(main.host().to_owned(), &wgpu::Limits::default()),
        main.host()
    );
    let cached = surface_memo::link_receiver(main.host().to_owned(), &limits);
    assert!(cached.contains("textureLoad(memo_tag"));
    assert!(cached.contains("tag.y==input.position.z"));
    super::super::shaders::validate(&cached);
    let producer = surface_outputs::test_author_surface_source(
        true,
        true,
        true,
        crate::canvas::CanvasAuxiliaryOutputs {
            depth: true,
            normal_roughness: true,
            motion_vectors: true,
            object_id: true,
        },
        true,
        quality,
    );
    let combined = generate_one(&p, ProgramConsumer::Main, 7)
        .unwrap()
        .apply(
            producer.clone() + "\n// XOR_COMPLETE_TERRAIN\n",
            ProgramConsumer::SurfaceRoughness,
            true,
        )
        .unwrap();
    verify_split(combined.host().to_owned(), quality, &limits);
    // 林下工程还使用无纹理矩入口。验证实际组装的代码，避免遗漏原地形法线分支。
    let basic = crate::production::SpecularAaMode::Disabled;
    let surface = surface_outputs::test_author_surface_source(
        true,
        true,
        true,
        crate::canvas::CanvasAuxiliaryOutputs {
            depth: true,
            normal_roughness: true,
            motion_vectors: true,
            object_id: true,
        },
        true,
        basic,
    );
    let combined = generate_one(&p, ProgramConsumer::Main, 7)
        .unwrap()
        .apply(
            surface + "\n// XOR_COMPLETE_TERRAIN\n",
            ProgramConsumer::SurfaceRoughness,
            true,
        )
        .unwrap();
    verify_split(combined.host().to_owned(), basic, &limits);
    let producer = surface_memo::producer(producer) + "\n// XOR_COMPLETE_TERRAIN\n";
    let producer = generate_one(&p, ProgramConsumer::Main, 7)
        .unwrap()
        .apply(producer, ProgramConsumer::SurfaceRoughness, true)
        .unwrap();
    let producer = surface_memo::link_receiver(producer.host().to_owned(), &limits);
    assert!(producer.contains("result.memo_key="));
    super::super::shaders::validate(&producer);
}

/// 同一入口在硬蒙版、风动概率覆盖和三种法线质量下都必须先判断可见性，
/// 再进入唯一的光照尾段。隐式导数留在分歧之前。
#[test]
fn opaque_material_and_wind_share_one_lighting_tail() {
    use crate::canvas_wgpu::scene::{alpha_coverage, wind};
    use crate::production::SpecularAaMode;
    let limits = wgpu::Limits {
        max_color_attachments: 7,
        max_color_attachment_bytes_per_sample: 72,
        max_sampled_textures_per_shader_stage: 32,
        ..Default::default()
    };
    let outputs = crate::canvas::CanvasAuxiliaryOutputs {
        depth: true,
        normal_roughness: true,
        motion_vectors: true,
        object_id: true,
    };
    for q in [
        SpecularAaMode::Disabled,
        SpecularAaMode::GeometricAndTexture,
        SpecularAaMode::TextureFootprint,
    ] {
        for leaves in [false, true] {
            let finish = |src: String| {
                let src = if leaves {
                    wind::shader::compose(src)
                } else {
                    src
                };
                surface_memo::link_receiver(alpha_coverage::source::compose(&src, leaves), &limits)
            };
            let main = finish(pipeline::test_author_family_source(
                true, true, true, q, 0, false, true, false,
            ));
            let fs = main.split_once("fn fs_scene(").unwrap().1;
            let (early, late) = fs.split_once("if memo_hit {").expect("接收端未接通");
            assert!(early.contains("let uv_dx = dpdx("));
            let (hit, miss) = late.split_once("} else {").unwrap();
            assert!(!hit.contains("textureSample") && !hit.contains("weather_deposition("));
            assert!(miss.contains("textureSampleGrad(base_color_texture,"));
            assert_eq!(fs.matches("var lit = indirect_environment(").count(), 1);
            super::super::shaders::validate(&main);
            let src =
                surface_outputs::test_author_surface_source(true, true, true, outputs, true, q);
            verify_split(
                if leaves {
                    wind::shader::compose(src)
                } else {
                    src
                },
                q,
                &limits,
            );
            let surface = finish(surface_memo::producer(
                surface_outputs::test_author_surface_source(true, true, true, outputs, true, q),
            ));
            let producer = surface.split_once("fn fs_surface(").unwrap().1;
            assert!(producer.contains("result.memo_key="));
            assert!(producer.contains("input.interaction_lighting.x,true);"));
            assert_eq!(producer.matches("weather_deposition(").count(), 1);
            super::super::shaders::validate(&surface);
        }
    }
    for args in [
        (1, false, true, false),
        (0, true, true, false),
        (0, false, false, false),
        (0, false, true, true),
    ] {
        let src = pipeline::test_author_family_source(
            true,
            true,
            true,
            SpecularAaMode::Disabled,
            args.0,
            args.1,
            args.2,
            args.3,
        );
        assert_eq!(surface_memo::link_receiver(src.clone(), &limits), src);
    }
}

/// 用真实生产拼装顺序核对光照只消费一次覆盖与天气，并且不提前读取 SSAO。
fn verify_split(src: String, q: crate::production::SpecularAaMode, limits: &wgpu::Limits) {
    use crate::canvas_wgpu::scene::{alpha_coverage, cloud_volume, split_light};
    let src = split_light::compose(src, q, true);
    for (final_receiver, late) in [(false, false), (true, false), (true, true)] {
        let deferred = split_light::visible_producer(src.clone(), final_receiver, late);
        let deferred = split_light::move_lights(cloud_volume::solar_receiver(
            alpha_coverage::source::compose(&deferred, true),
            limits,
        ));
        let entry = deferred.split_once("fn fs_surface(").unwrap().1;
        assert!(
            entry.find("result.surface_color=").unwrap()
                < entry.find("var lit = indirect_environment(").unwrap()
        );
        assert_eq!(entry.matches("weather_deposition(").count(), 1);
        super::super::shaders::validate(&deferred);
        #[cfg(debug_assertions)]
        if late && deferred.contains("fn ag_height_15(") && !deferred.contains("var ag_pending") {
            // 和产品使用相同的作者图与完整光照模板，防止改动后备读取时静默失配。
            let mut guarded = deferred.clone();
            surface_outputs::guard_terrain_inputs(&mut guarded);
            assert!(guarded.contains("let ag_override_pbr="));
            assert!(guarded.contains("if !terrain_frame.fine "));
            let forward = |src: &str| src.find("@fragment fn fs_surface(").unwrap();
            assert_eq!(
                &deferred[..forward(&deferred)],
                &guarded[..forward(&guarded)]
            );
            super::super::shaders::validate(&guarded);
            for mode in [
                "terrain-single",
                "terrain-normal",
                "terrain-point",
                "terrain-dry",
            ] {
                let mut probe = deferred.clone();
                surface_outputs::observe_terrain(&mut probe, mode);
                assert_ne!(probe, deferred);
                super::super::shaders::validate(&probe);
            }
        }
        let receiver = pipeline::shader_source_with_material_quality(true, true, true, q);
        let receiver = crate::canvas_wgpu::scene::fog::source::finalize(&receiver);
        let receiver = split_light::visible_receiver(
            &alpha_coverage::source::compose(&receiver, true),
            limits,
            final_receiver,
            late,
        );
        assert_eq!(receiver.contains("sun_prefetch(at);"), late);
        assert_eq!(receiver.contains("response.w>=10.0"), late);
        assert_eq!(entry.contains("incident_normal,10.0+"), late);
        let resolved = receiver.split_once("fn fs_resolve(").unwrap().1;
        assert!(resolved.contains("sun_grid_direct("));
        assert!(!resolved.contains("weather_deposition("));
        assert_eq!(resolved.matches("indirect_environment(").count(), 1);
        super::super::shaders::validate(&receiver);
        assert_eq!(
            resolved.contains("shadow_visibility(hit.xyz,response.xyz"),
            final_receiver
        );
        if final_receiver {
            assert!(entry.contains("vec4<f32>(incident_normal,tag)"));
            assert!(entry
                .contains("vec4<f32>(shadow_weight,ground_exposure,weather_sky_visibility,tag)"));
            assert!(entry
                .contains("vec4<f32>(shadow_weight,occlusion,weather_wetness,thin_direct_share)"));
            assert!(resolved.contains("if response.w<0.0"));
        }
    }
    let src = split_light::move_lights(cloud_volume::solar_receiver(
        alpha_coverage::source::compose(&src, true),
        limits,
    ));
    let fs = src.split_once("fn fs_surface(").unwrap().1;
    assert_eq!(fs.matches("weather_deposition(").count(), 1);
    assert_eq!(fs.matches("var lit = indirect_environment(").count(), 1);
    assert!(fs.contains("input.interaction_lighting.x,true);"));
    assert!(!fs.contains("screen_ao_visibility("));
    assert!(fs.contains("result.ambient_light=vec4<f32>(indirect,split_transmission);"));
    assert!(src.contains("@group(4) @binding(15)"));
    super::super::shaders::validate(&src);
}
