//! 新source12接纳原全部表面字段；旧版本与Cook-only产物仍显式拒绝。
use super::*;

#[test]
fn schema12_keeps_all_previous_layer_coordinate_and_raster_contracts() {
    let mut payload = MaterialPayload {
        schema: MATERIAL_SCHEMA_V12.into(),
        ..Default::default()
    };
    payload.parameters.double_sided = Some(false);
    payload.parameters.mask_coverage = Some(crate::MaterialMaskCoverage::HardCutoff);
    payload.parameters.clearcoat = Some(Default::default());
    payload.parameters.specular = Some(Default::default());
    payload.parameters.ior = Some(1.5);
    payload.parameters.transmission = Some(Default::default());
    payload.parameters.volume = Some(Default::default());
    payload.parameters.anisotropy = Some(Default::default());
    payload.parameters.sheen = Some(Default::default());
    payload.textures.coordinates.base_color = Some(crate::TextureUvTransform {
        tex_coord: 1,
        ..Default::default()
    });
    payload.validate().unwrap();
    let native = payload
        .to_source_string(crate::AssetId::from_virtual_path)
        .unwrap();
    assert_eq!(MaterialPayload::from_source_str(&native).unwrap(), payload);
    let toml = toml::to_string(&payload).unwrap();
    assert_eq!(MaterialPayload::from_toml_str(&toml).unwrap(), payload);
    payload.schema = "xor-material/10".into();
    assert!(payload.validate().is_err());
    assert!(payload
        .to_source_string(crate::AssetId::from_virtual_path)
        .is_err());
}

#[test]
fn program_kind_extension_and_schema_are_one_contract() {
    for (kind, wrong_extension) in [
        (
            MaterialProgramSource::Wgsl {
                path: "shader.xsl".into(),
                interface: Default::default(),
            },
            true,
        ),
        (
            MaterialProgramSource::Xsl {
                path: "shader.wgsl".into(),
            },
            true,
        ),
        (
            MaterialProgramSource::Wgsl {
                path: "../shader.wgsl".into(),
                interface: Default::default(),
            },
            true,
        ),
        (
            MaterialProgramSource::Wgsl {
                path: "shader.WGSL".into(),
                interface: Default::default(),
            },
            false,
        ),
    ] {
        let mut payload = MaterialPayload {
            schema: MATERIAL_SCHEMA_V12.into(),
            program: Some(kind),
            ..Default::default()
        };
        assert_eq!(payload.validate().is_err(), wrong_extension);
        payload.schema = "xor-material/9".into();
        assert!(payload.validate().is_err());
    }
}

#[test]
fn direct_payload_validation_rejects_two_program_authorities_and_uncooked_graph() {
    let graph = std::sync::Arc::new(crate::MaterialGraph::new(
        vec![],
        crate::MaterialGraphSurfaceOutput::default(),
    ));
    let mut payload = MaterialPayload {
        graph: Some(crate::MaterialGraphOverride::Graph(graph)),
        ..Default::default()
    };
    payload.validate().unwrap();
    assert!(payload.validate_cooked_program().is_err());
    payload.program = Some(MaterialProgramSource::Wgsl {
        path: "paint.wgsl".into(),
        interface: Default::default(),
    });
    assert!(payload.validate().is_err());
}
