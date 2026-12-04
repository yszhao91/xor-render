//! CPU只证明纯目录/Shader合法性；实际附件、正常贴图与查询由新GPU综合合同证明。
mod motion;
mod normal_statistics;
mod reverse_resolve;
mod specular_aa;
mod temporal_aa;
use super::*;
use crate::{
    canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot},
    canvas_wgpu::scene::mesh::SceneMesh,
};
use wgpu::naga::{Binding, ScalarKind, TypeInner, VectorSize};

fn parse(source: &str) -> wgpu::naga::Module {
    let module = wgpu::naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
    module
}
fn output(
    module: &wgpu::naga::Module,
    entry: &str,
    location: u32,
) -> Option<wgpu::naga::TypeInner> {
    let entry = module
        .entry_points
        .iter()
        .find(|e| e.name == entry)
        .unwrap();
    let result = entry.function.result.as_ref()?;
    let TypeInner::Struct { members, .. } = &module.types[result.ty].inner else {
        return None;
    };
    let member = members.iter().find(|m| matches!(&m.binding, Some(Binding::Location { location: actual, .. }) if *actual == location))?;
    Some(module.types[member.ty].inner.clone())
}

#[test]
fn shared_surface_entries_validate_all_requested_outputs_and_integer_abi() {
    for bits in 1..16 {
        let outputs = CanvasAuxiliaryOutputs {
            depth: bits & 1 != 0,
            normal_roughness: bits & 2 != 0,
            object_id: bits & 4 != 0,
            motion_vectors: bits & 8 != 0,
        };
        for storage in [false, true] {
            let module = parse(&shader::source_for_layout(storage, true, true, outputs));
            assert_eq!(
                output(&module, "fs_surface", 0).is_some(),
                outputs.normal_roughness
            );
            let id = output(&module, "fs_surface", 1);
            assert_eq!(id.is_some(), outputs.object_id);
            if let Some(id) = id {
                assert!(
                    matches!(id, TypeInner::Vector { size: VectorSize::Bi, scalar } if scalar.kind == ScalarKind::Uint && scalar.width == 4)
                );
            }
            assert_eq!(
                output(&module, "fs_surface", 2).is_some(),
                outputs.motion_vectors
            );
            let identity = module
                .global_variables
                .iter()
                .find(|(_, v)| v.name.as_deref() == Some("surface_ids"));
            assert_eq!(identity.is_some(), outputs.object_id && storage);
            if let Some((_, identity)) = identity {
                assert_eq!(
                    identity.binding,
                    Some(wgpu::naga::ResourceBinding {
                        group: 2,
                        binding: 9
                    })
                );
            }
        }
        for samples in [1, 4] {
            let module = parse(&resolve::source(outputs, samples));
            reverse_resolve::assert_reverse_resolve(&module);
            assert_eq!(output(&module, "fs_resolve", 0).is_some(), outputs.depth);
            assert_eq!(
                output(&module, "fs_resolve", 3).is_some(),
                outputs.motion_vectors
            );
            assert_eq!(
                output(&module, "fs_resolve", 1).is_some(),
                outputs.normal_roughness
            );
            let id = output(&module, "fs_resolve", 2);
            assert_eq!(id.is_some(), outputs.object_id);
            if let Some(id) = id {
                assert!(
                    matches!(id, TypeInner::Scalar(scalar) if scalar.kind == ScalarKind::Uint && scalar.width == 4)
                );
            }
        }
    }
}

#[test]
fn source_identity_cold_directory_preserves_real_ids_and_exact_capacity() {
    use identity::SourceIdentityPlan;
    let mut scene = CanvasSceneSnapshot {
        objects: ["z", "a", "m"]
            .map(|id| CanvasSceneObject::new(id, CanvasSceneShape::Cube))
            .into(),
        ..Default::default()
    };
    let mesh = SceneMesh {
        instance_objects: [Some("z"), None, Some("a"), Some("z"), Some("m")]
            .map(|s| s.map(str::to_owned))
            .into(),
        ..Default::default()
    };
    let limits = wgpu::Limits {
        max_buffer_size: 20,
        max_storage_buffer_binding_size: 20,
        ..Default::default()
    };
    let plan = SourceIdentityPlan::new(&limits, &scene, &mesh, true).unwrap();
    assert_eq!(plan.tokens, [3, 0, 1, 3, 2]);
    assert_eq!(plan.lookup.as_ref(), ["", "a", "m", "z"]);
    assert_eq!(plan.bytes, 20);
    scene.objects.reverse();
    let reordered = SourceIdentityPlan::new(&limits, &scene, &mesh, false).unwrap();
    assert_eq!(reordered.tokens, plan.tokens);
    assert_eq!(reordered.lookup, plan.lookup);
    let short = wgpu::Limits {
        max_buffer_size: 19,
        ..limits
    };
    assert!(matches!(
        SourceIdentityPlan::new(&short, &scene, &mesh, true),
        Err(
            crate::canvas_wgpu::CanvasRenderError::SceneBufferCapacityExceeded {
                required_bytes: 20,
                max_bytes: 19,
                ..
            }
        )
    ));
    scene.objects.push(scene.objects[0].clone());
    assert!(matches!(
        SourceIdentityPlan::new(&limits, &scene, &mesh, true),
        Err(crate::canvas_wgpu::CanvasRenderError::InvalidSceneInstance { .. })
    ));
    let empty = SourceIdentityPlan::new(
        &limits,
        &CanvasSceneSnapshot::default(),
        &SceneMesh::default(),
        true,
    )
    .unwrap();
    assert_eq!(empty.bytes, 4);
    assert_eq!(empty.lookup.as_ref(), [""]);
}
