//! 实际源组合的ABI/资源门；Naga不替代真实GPU图像合同。
use super::super::source_surface_layers::compose_with_lightmaps;
use crate::{canvas_wgpu::scene::materials::MaterialParameters, production::SpecularAaMode};
use wgpu::naga::{self, TypeInner};
fn validate(source: &str) -> naga::Module {
    let m = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&m)
    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    m
}
fn structure<'a>(m: &'a naga::Module, name: &str) -> (&'a [naga::StructMember], u32) {
    let (_, t) = m
        .types
        .iter()
        .find(|(_, t)| t.name.as_deref() == Some(name))
        .unwrap();
    let TypeInner::Struct { members, span } = &t.inner else {
        panic!("结构体ABI")
    };
    (members, *span)
}
fn count(m: &naga::Module, group: u32, binding: u32) -> usize {
    m.global_variables
        .iter()
        .filter(|(_, g)| g.binding == Some(naga::ResourceBinding { group, binding }))
        .count()
}

#[test]
fn lightmap_injection_accepts_lf_and_windows_crlf_without_touching_other_fragments() {
    let source = compose_with_lightmaps(
        true,
        true,
        false,
        SpecularAaMode::Disabled,
        0,
        false,
        false,
        false,
        false,
        false,
    )
    .replace("\r\n", "\n");
    for newline in ["\n", "\r\n"] {
        let before = source.replace('\n', newline);
        let native = include_str!("../../shaders/scene_geometry.wgsl")
            .rsplit_once("@fragment")
            .unwrap()
            .1
            .trim_start()
            .replace("\r\n", "\n")
            .replace('\n', newline);
        let after = super::apply(before, 0);
        assert_eq!(
            after
                .matches("initialize_lightmap(input, material);")
                .count(),
            1
        );
        assert!(after.contains(&native), "作者色片元须逐字节保留");
        validate(&after);
    }
}
#[test]
fn ind05_lightmap_actual_shader_families_and_parameter_prefix_are_valid() {
    for storage in [false, true] {
        for k in [128usize, 129, 130, 132, 136, 144, 192, 255] {
            let source = compose_with_lightmaps(
                storage,
                true,
                true,
                SpecularAaMode::Disabled,
                (k & 7) as u8,
                k & 8 != 0,
                k & 16 != 0,
                k & 32 != 0,
                k & 64 != 0,
                true,
            );
            let m = validate(&source);
            let (members, span) = structure(&m, "MaterialParams");
            assert_eq!(span, 224);
            assert_eq!(MaterialParameters::BYTE_SIZE, 224);
            assert_eq!(
                members
                    .iter()
                    .find(|m| m.name.as_deref() == Some("lightmap_atlas"))
                    .unwrap()
                    .name
                    .as_deref(),
                Some("lightmap_atlas")
            );
            assert_eq!(
                members
                    .iter()
                    .find(|m| m.name.as_deref() == Some("lightmap_atlas"))
                    .unwrap()
                    .offset,
                176
            );
            assert_eq!(
                members.last().unwrap().name.as_deref(),
                Some("named_parameters")
            );
            assert_eq!(members.last().unwrap().offset, 208);
            assert_eq!(
                u64::from(structure(&m, "SceneParams").1),
                crate::canvas_wgpu::scene::SCENE_PARAMS_SIZE
            );
            assert_eq!(count(&m, 1, 40), 1);
            assert_eq!(count(&m, 2, 5), 1);
            let old = validate(&compose_with_lightmaps(
                storage,
                true,
                true,
                SpecularAaMode::Disabled,
                (k & 7) as u8,
                k & 8 != 0,
                k & 16 != 0,
                k & 32 != 0,
                k & 64 != 0,
                false,
            ));
            assert_eq!(count(&old, 1, 40), 0, "无binding族不得占额外采样槽");
        }
    }
    let mut p = MaterialParameters::from(&crate::production::ResolvedRenderMaterial::inline(
        "ind05",
        Default::default(),
    ));
    let old = p.signature();
    assert_eq!(old[27], 0);
    assert_eq!(old.len(), 56);
    p.optics[3] = 1.;
    p.lightmap_atlas = [0.5, 1., 0.5, 0.];
    assert!(p.validate().is_ok());
    p.optics[3] = 0.5;
    assert!(p.validate().is_err());
    p.optics[3] = 1.;
    p.lightmap_atlas[2] = 0.75;
    assert!(p.validate().is_err());
}

#[test]
fn lightmap_initialization_is_surface_only_and_keeps_native_author_color_entry_unchanged() {
    let native = include_str!("../../shaders/scene_geometry.wgsl")
        .rsplit_once("@fragment")
        .unwrap()
        .1
        .trim_start();
    assert!(native.starts_with("fn fs_authored_line("));
    assert!(native.contains("load_material(input)"));
    let init = "initialize_lightmap(input, material);";
    for storage in [false, true] {
        for quality in [
            SpecularAaMode::Disabled,
            SpecularAaMode::GeometricAndTexture,
        ] {
            let before = compose_with_lightmaps(
                storage, true, false, quality, 0, false, false, false, false, false,
            );
            let after = compose_with_lightmaps(
                storage, true, false, quality, 0, false, false, false, false, true,
            );
            assert!(before.contains(native));
            assert!(after.contains(native), "Native作者色片元不得被Lightmap改写");
            assert_eq!(before.matches(init).count(), 0);
            assert_eq!(after.matches(init).count(), 1);
            let surface = after
                .split_once("fn fs_scene(")
                .unwrap()
                .1
                .split_once("\n}")
                .unwrap()
                .0;
            assert_eq!(surface.matches(init).count(), 1);
            validate(&after);
        }
    }
}
