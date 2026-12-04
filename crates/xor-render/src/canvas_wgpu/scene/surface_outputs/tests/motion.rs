//! 验证真实生成Shader的CPU/GPU合同，不能将IR合法性当作GPU运动能力验收。
use super::{CanvasAuxiliaryOutputs, parse, shader};
use wgpu::naga::{AddressSpace, ResourceBinding, StorageAccess, TypeInner};

#[test]
fn motion_source_and_view_uniform_abi_preserve_old_instance_layouts() {
    let outputs = CanvasAuxiliaryOutputs {
        motion_vectors: true,
        ..CanvasAuxiliaryOutputs::NONE
    };
    for storage in [false, true] {
        let module = parse(&shader::source_for_layout(storage, true, true, outputs));
        for (name, bytes, offsets) in [
            ("PreviousMotionSource", 144, &[0, 64, 80][..]),
            ("MotionViewUniform", 128, &[0, 64, 80, 96, 112][..]),
        ] {
            let (_, actual) = module
                .types
                .iter()
                .find(|(_, t)| t.name.as_deref() == Some(name))
                .unwrap();
            let TypeInner::Struct { members, span } = &actual.inner else {
                panic!("实际结构应有固定ABI")
            };
            assert_eq!(*span, bytes);
            assert_eq!(
                members.iter().map(|m| m.offset).collect::<Vec<_>>(),
                offsets
            );
        }
        for (name, binding, space) in [
            (
                "previous_motion_sources",
                10,
                AddressSpace::Storage {
                    access: StorageAccess::LOAD,
                },
            ),
            ("motion_view", 11, AddressSpace::Uniform),
            (
                "motion_lod_selected",
                12,
                AddressSpace::Storage {
                    access: StorageAccess::LOAD,
                },
            ),
        ] {
            let (_, variable) = module
                .global_variables
                .iter()
                .find(|(_, v)| v.name.as_deref() == Some(name))
                .unwrap();
            assert_eq!(
                variable.binding,
                Some(ResourceBinding { group: 2, binding })
            );
            assert_eq!(variable.space, space);
        }
    }
    let state = super::super::SurfaceOutputState::new();
    assert_eq!(state.producers.len(), 16);
    assert_eq!(state.resolves.len(), 32);
    assert_eq!(state.programs.len(), 32);
    assert_eq!(state.prepared_pipeline_count(), 0);
}

#[test]
fn motion_actual_layout_admission_rejects_missing_storage_without_charging_disabled() {
    use super::super::motion_limits::validate_limits;
    use crate::canvas_wgpu::CanvasRenderError;
    let outputs = CanvasAuxiliaryOutputs {
        motion_vectors: true,
        depth: true,
        normal_roughness: true,
        object_id: true,
    };
    let limits = wgpu::Limits {
        max_storage_buffers_per_shader_stage: 8,
        max_bindings_per_bind_group: 13,
        max_uniform_buffers_per_shader_stage: 3,
        max_dynamic_uniform_buffers_per_pipeline_layout: 3,
        max_inter_stage_shader_variables: 12,
        max_color_attachments: 4,
        ..Default::default()
    };
    validate_limits(&limits, true, true, outputs).unwrap();
    let short = wgpu::Limits {
        max_storage_buffers_per_shader_stage: 7,
        ..limits.clone()
    };
    assert!(matches!(
        validate_limits(&short, true, true, outputs),
        Err(CanvasRenderError::UnsupportedMotionVectors {
            limit: "max_storage_buffers_per_shader_stage",
            required: 8,
            available: 7
        })
    ));
    let attributes = wgpu::Limits {
        max_storage_buffers_per_shader_stage: 0,
        ..limits
    };
    assert!(matches!(
        validate_limits(&attributes, false, false, outputs),
        Err(CanvasRenderError::UnsupportedMotionVectors {
            limit: "max_storage_buffers_per_shader_stage",
            required: 2,
            available: 0
        })
    ));
    validate_limits(&attributes, false, false, CanvasAuxiliaryOutputs::NONE).unwrap();
}
