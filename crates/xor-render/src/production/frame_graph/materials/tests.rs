//! 后端无关真实描述/Read合同；纯图测试不冒充设备上传或Shader图像验收。
use super::*;
use crate::production::frame_graph::{
    assembly, CompiledProductionGraph, EnvironmentGraphState, MeshLodGraphState,
    OcclusionGraphState, ProductionPass, ProductionRendererConfig,
};
use crate::{AccessMode, ResourceType};
use std::sync::Arc;

fn texture(key: &str) -> MaterialGraphTexture {
    MaterialGraphTexture {
        derived_payload_digest: None,
        key: key.into(),
        source_revision: 17,
        first_source_mip: 2,
        extent: [7, 3],
        mip_count: 3,
        format: MaterialGraphTextureFormat::Rgba8UnormSrgb,
    }
}
fn sampling() -> [u32; 72] {
    let mut row = [0; 72];
    row[..10].fill(1.0_f32.to_bits());
    for slot in 0..5 {
        row[12 + slot * 8] = 1.0f32.to_bits();
        row[17 + slot * 8] = 1.0f32.to_bits();
        row[52 + slot * 4..56 + slot * 4].copy_from_slice(&[1, 1, 1, 0]);
    }
    row
}

fn coat_sampling() -> [u32; 44] {
    let mut row = [0; 44];
    row[..6].fill(1.0_f32.to_bits());
    for slot in 0..3 {
        row[8 + slot * 8] = 1.0_f32.to_bits();
        row[13 + slot * 8] = 1.0_f32.to_bits();
        row[32 + slot * 4..36 + slot * 4].copy_from_slice(&[1, 1, 1, 0]);
    }
    row
}

#[test]
fn material_tail_and_sampling_imports_match_real_consumers_and_reject_invalid_layouts() {
    let config = ProductionRendererConfig {
        gpu_visibility: false,
        gpu_local_lights: false,
        ..Default::default()
    };
    let layout = Arc::new(MaterialGraphLayout {
        textures: Arc::from([texture("a_base"), texture("b_normal")]),
        sampling: Arc::from([sampling()]),
        specular_sampling: Arc::from([]),
        coating_sampling: Arc::from([coat_sampling()]),
        mask_sources: Arc::from([None, Some("a_base".into()), Some("missing".into())]),
        fallback_bank: true,
        ..Default::default()
    });
    assert_eq!(layout.textures[0].logical_bytes(), Some(100));
    let (graph, _) = assembly::build_with_material_resources(
        config,
        EnvironmentGraphState::Fallback,
        None,
        OcclusionGraphState::Render {
            seed_nonempty: true,
            view_count: 2,
        },
        MeshLodGraphState::Disabled,
        &[],
        &[],
        &layout,
    );
    let hdr = graph
        .passes()
        .find(|pass| pass.name == "HdrForward")
        .unwrap();
    let shadow = graph
        .passes()
        .find(|pass| pass.name == "ShadowMap")
        .unwrap();
    let depth = graph
        .passes()
        .find(|pass| pass.name == "OccluderDepth")
        .unwrap();
    let material = graph
        .resources()
        .filter(|resource| {
            [
                "material_texture_",
                "material_fallback_",
                "material_sampling288_",
                "material_coating176_",
            ]
            .iter()
            .any(|prefix| resource.name.starts_with(prefix))
        })
        .collect::<Vec<_>>();
    assert_eq!(material.len(), 8, "两实际尾纹理、四bank分配、一个288B参数");
    for resource in material {
        assert!(!resource.transient);
        assert!(hdr.inputs.contains(&(resource.id, AccessMode::Read)));
        assert!(!depth.inputs.iter().any(|(id, _)| *id == resource.id));
        assert!(
            graph
                .passes()
                .all(|pass| !pass.outputs.iter().any(|(id, _)| *id == resource.id)),
            "真实FrameUploads在生产图前编码，不造模拟UploadPass"
        );
        if resource.name.starts_with("material_texture_") {
            assert_eq!(resource.resource_type, ResourceType::Texture);
            assert_eq!(
                (resource.width, resource.height, resource.size),
                (Some(7), Some(3), Some(100))
            );
            assert!(resource.name.contains("_r17_first2_mips3_Rgba8UnormSrgb"));
        }
        let shadow_used = resource.name.contains("a_base")
            || resource.name.contains("white_srgb")
            || resource.name.contains("missing")
            || resource.name.starts_with("material_sampling288_");
        assert_eq!(
            shadow.inputs.contains(&(resource.id, AccessMode::Read)),
            shadow_used
        );
        if resource.name.starts_with("material_coating176_") {
            assert_eq!(resource.size, Some(176));
            assert!(!shadow.inputs.iter().any(|(id, _)| *id == resource.id));
        }
        if resource.name.starts_with("material_sampling288_") {
            assert_eq!(resource.resource_type, ResourceType::Buffer);
            assert_eq!(resource.size, Some(288));
        }
    }
    assert!(graph.topological_sort().is_ok());
    let compile = |material| {
        CompiledProductionGraph::compile_with_material_resources(
            config,
            EnvironmentGraphState::Fallback,
            None,
            OcclusionGraphState::Disabled,
            MeshLodGraphState::Disabled,
            Arc::from([]),
            Arc::from([]),
            material,
        )
    };
    let compiled = compile(layout.clone()).unwrap();
    assert!(Arc::ptr_eq(compiled.material_layout(), &layout));
    let legacy =
        CompiledProductionGraph::compile_with_environment(config, EnvironmentGraphState::Fallback)
            .unwrap();
    assert_eq!(compiled.passes(), legacy.passes());
    assert!(compiled.passes().contains(&ProductionPass::ShadowMap));
    let mut invalid = Vec::new();
    let mut bad = (*layout).clone();
    bad.textures = Arc::from([texture("same"), texture("same")]);
    invalid.push(bad);
    let mut bad = (*layout).clone();
    let mut zero = texture("zero");
    zero.extent[0] = 0;
    bad.textures = Arc::from([zero]);
    invalid.push(bad);
    let mut bad = (*layout).clone();
    let mut row = sampling();
    row[0] = f32::NAN.to_bits();
    bad.sampling = Arc::from([row]);
    invalid.push(bad);
    let mut bad = (*layout).clone();
    let mut row = sampling();
    row[11] = 1;
    bad.sampling = Arc::from([row]);
    invalid.push(bad);
    let mut bad = (*layout).clone();
    bad.fallback_bank = false;
    invalid.push(bad);
    for bad in invalid {
        assert!(compile(Arc::new(bad)).is_err());
    }
}
