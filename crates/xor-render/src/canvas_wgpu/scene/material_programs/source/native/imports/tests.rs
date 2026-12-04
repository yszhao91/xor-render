//! Host只从Core可信typed目录生成原wrapper；实际IR重定向由共同最终source门验证。
use super::super::super::sampling;
use super::*;

#[test]
fn linked_sampling_consumes_exact_imports_and_reuses_original_fifteen_slots() {
    for ordinal in 0..15 {
        let source=format!("fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{{var r=XorSurface();r.roughness=xsl_sample_{ordinal}(i,vec2<f32>(0.0),vec2<f32>(0.0),vec2<f32>(0.0),0u).x;r.connected=4u;return r;}}");
        let program =
            xor_xsl::native_wgsl::compile(&source, "link.wgsl", &Default::default()).unwrap();
        let host = xor_xsl::native_wgsl::host_interface(&program).unwrap();
        assert!(wrappers(&program, &host, 0).is_err());
        let linked = wrappers(&program, &host, 1 << ordinal).unwrap();
        assert!(linked.contains(&format!(
            "let sampled=ag_sample_{ordinal}(raw,gx,gy,custom)"
        )));
        assert!(linked.contains("input.uv0_dx,input.uv1_dx"));
        let fields = &host.exports.input_uv_fields;
        assert!(linked.contains(&format!(
            "raw=select(input.{},input.{},second)",
            fields[0], fields[1]
        )));
        for import in &host.bindings.textures {
            assert_eq!(
                linked.matches(&format!("fn {}(", import.name)).count(),
                1,
                "每个可信typed导入仅生成一个真实host wrapper"
            );
        }
        assert!(!linked.contains("fn material("), "宿主不得拼作者源函数");
        assert_eq!(linked.matches("let sampled=ag_sample_").count(), 1);
        assert!(linked.contains(&host.bridge_source));
    }
}

#[test]
fn five_operations_per_slot_link_once_to_original_owner_and_validate_actual_wgsl() {
    for slot in 0..15 {
        let author=format!("fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{{var r=XorSurface();let a=xsl_sample_{slot}(i,vec2<f32>(0.2),vec2<f32>(0.0),vec2<f32>(0.0),1u);let b=xsl_sample_lod_{slot}(i,vec2<f32>(0.3),1.25,1u);let c=xsl_load_checked_{slot}(vec2<i32>(1,0),1);let d=xsl_texture_size_{slot}(1);let e=xsl_texture_levels_{slot}();r.roughness=a.x+b.y+c.value.z+select(0.0,1.0,c.valid)+f32(d.x+e);r.connected=4u;return r;}}");
        let module =
            xor_xsl::native_wgsl::compile(&author, "explicit-mips.wgsl", &Default::default())
                .unwrap();
        let host = xor_xsl::native_wgsl::host_interface(&module).unwrap();
        assert_eq!(host.bindings.textures.len(), 5);
        let linked = wrappers(&module, &host, 1 << slot).unwrap();
        let base = include_str!("../../../../shaders/material_sampling.wgsl");
        let (matrix, texture, sampler, _) = sampling::slot_info(slot);
        let mut source=format!("{base}\n@group(1)@binding(1)var base_color_texture:texture_2d<f32>;@group(1)@binding(2)var normal_texture:texture_2d<f32>;@group(1)@binding(3)var metallic_roughness_texture:texture_2d<f32>;@group(1)@binding(4)var occlusion_texture:texture_2d<f32>;@group(1)@binding(5)var emissive_texture:texture_2d<f32>;@group(1)@binding(6)var material_sampler:sampler;@group(1)@binding(8)var normal_sampler:sampler;@group(1)@binding(9)var metallic_roughness_sampler:sampler;@group(1)@binding(10)var occlusion_sampler:sampler;@group(1)@binding(11)var emissive_sampler:sampler;\n");
        source = sampling::append_bindings(source, 15);
        source.push_str(&super::super::super::fields::declarations());
        source.push_str(include_str!("../../common.wgsl"));
        source.push_str(&sampling::function(slot));
        source.push_str(&linked);
        let parsed = wgpu::naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&parsed)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
        assert!(linked.contains(&format!(
            "textureSampleLevel({texture},{sampler},p,physical_lod)"
        )));
        assert!(linked.contains("lod-f32("));
        assert!(
            linked.contains("ag_finite2(p)&&ag_finite(lod)"),
            "LOD边界复用原exact f32有限值Owner，不能另设近似阈值"
        );
        assert!(!linked.contains("3.402823e38"));
        assert!(linked.contains("physical_level>=textureNumLevels"));
        assert!(linked.contains(&format!("let c={matrix}")));
        assert!(!linked.contains("gradientScale"));
        for import in &host.bindings.textures {
            assert_eq!(linked.matches(&format!("fn {}(", import.name)).count(), 1);
        }
    }
}
