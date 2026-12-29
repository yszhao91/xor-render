//! 全精度附件的两种布局。保留原算术顺序和可逐项核对的旧解码入口。
use super::{visible, ScenePipelines};

pub(in crate::canvas_wgpu::scene) fn surface(p: &ScenePipelines, source: String) -> String {
    let Some(program) = p.split.as_ref() else {
        return source;
    };
    if !source.contains("// XOR_SPLIT_LIGHT") {
        return source;
    }
    let source = if program.wet_receiver && source.contains("let binary_material=") {
        super::wet::producer(source)
    } else {
        source
    };
    if program.reuse_exposure && source.contains("let binary_material=") {
        producer(source)
    } else if !program.deferred && program.position_depth {
        visible::share_sun(source)
    } else {
        source
    }
}

// 18..19 表示两个暴露量恰为 1，20..27 表示二元金属度、二元薄片和一个单位暴露量。
// 不量化遮蔽、湿度或可见度。两路都连续时仍用原合同重取暴露。
fn producer(src: String) -> String {
    let branch = "result.surface_response=vec4<f32>(shadow_weight,occlusion,weather_wetness,thin_direct_share);";
    assert_eq!(src.matches(branch).count(), 1);
    src.replace(branch, include_str!("reuse_write.wgsl"))
}

pub(super) fn receiver(src: String) -> String {
    let branch = "if response.w>=10.0 {";
    assert_eq!(src.matches(branch).count(), 1);
    src.replace(
        branch,
        &format!("{} {branch}", include_str!("reuse_read.wgsl")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas_wgpu::scene::{
        alpha_coverage, cloud_volume, fog, pipeline, split_light,
        surface_outputs::test_author_surface_source, wind,
    };
    use wgpu::naga;

    fn validate(src: &str) {
        let module = naga::front::wgsl::parse_str(src)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(src)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
    }

    #[test]
    fn shared_inputs_have_matching_writers_and_readers() {
        let quality = crate::production::SpecularAaMode::GeometricAndTexture;
        let limits = wgpu::Limits {
            max_sampled_textures_per_shader_stage: 32,
            ..Default::default()
        };
        let outputs = crate::canvas::CanvasAuxiliaryOutputs {
            normal_roughness: true,
            motion_vectors: true,
            object_id: true,
            ..Default::default()
        };
        let raw = test_author_surface_source(true, true, true, outputs, true, quality);
        let full = split_light::compose(wind::shader::compose(raw), quality, true);
        let link = |src: &str| {
            cloud_volume::solar_receiver(alpha_coverage::source::compose(src, true), &limits)
        };
        let dual = visible::share_sun(link(&full));
        let fs = dual.split_once("fn fs_surface(").unwrap().1;
        assert_eq!(fs.matches("weather_deposition(").count(), 1);
        assert!(!fs.contains("surface_response"));
        validate(&dual);
        let linked = link(&visible::producer(full, true, true));
        let wet = super::super::wet::producer(linked.clone());
        assert!(wet.contains("result.ambient_light.w=-roughness;"));
        validate(&wet);
        validate(&producer(wet));
        let material = producer(linked);
        assert!(material.contains("18.0+thin_direct_share"));
        assert!(material.contains("let tag=20.0+select("));
        validate(&material);
        let base = pipeline::shader_source_with_material_quality(true, true, true, quality);
        let fog = fog::source::finalize(&base);
        let resolve = visible::receiver(
            &alpha_coverage::source::compose(&fog, true),
            &limits,
            true,
            true,
        );
        let wet = super::super::wet::receiver(resolve.clone());
        assert!(wet.contains("let roughness=abs(n.w);"));
        validate(&wet);
        let resolve = receiver(resolve);
        assert!(resolve.contains("if response.w>=18.0"));
        assert_eq!(
            resolve.matches("weather_shelter_exposure(hit.xyz,").count(),
            1
        );
        validate(&resolve);
        validate(&super::super::wet::receiver(resolve));
    }
}
