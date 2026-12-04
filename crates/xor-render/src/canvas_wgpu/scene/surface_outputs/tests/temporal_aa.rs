//! 内部预测深度同实际previous clip；解析仍使用同一个最近反向sample。
use super::{output, parse};
use crate::canvas::CanvasAuxiliaryOutputs;
use wgpu::naga::{ScalarKind, TypeInner};

#[test]
fn temporal_surface_prediction_validates_storage_attributes_and_five_resolve_outputs() {
    for normal in [false, true] {
        let outputs = CanvasAuxiliaryOutputs {
            depth: true,
            object_id: true,
            motion_vectors: true,
            normal_roughness: normal,
        };
        for storage in [false, true] {
            let module = parse(&super::super::shader::source_for_temporal_layout(
                storage, true, true, outputs, true,
            ));
            assert!(matches!(output(&module, "fs_surface", 3),
                Some(TypeInner::Scalar(scalar)) if scalar.kind == ScalarKind::Float));
        }
        for samples in [1, 4] {
            let module = parse(&super::super::resolve::source_with_predicted(
                outputs, samples, true,
            ));
            super::reverse_resolve::assert_reverse_resolve(&module);
            assert!(matches!(output(&module, "fs_resolve", 4),
                Some(TypeInner::Scalar(scalar)) if scalar.kind == ScalarKind::Float));
        }
    }
}

#[test]
fn temporal_surface_five_mrt_and_actual_format_cost_are_admitted_before_creation() {
    let outputs = CanvasAuxiliaryOutputs {
        depth: true,
        object_id: true,
        motion_vectors: true,
        normal_roughness: true,
    };
    let exact = wgpu::Limits {
        max_color_attachments: 5,
        max_color_attachment_bytes_per_sample: 28,
        max_sampled_textures_per_shader_stage: 10,
        max_bindings_per_bind_group: 11,
        max_uniform_buffer_binding_size: 256,
        ..Default::default()
    };
    super::super::temporal_limits::validate(&exact, outputs, true).unwrap();
    // 四附件设备默认路径仍可用；真正TAA必须明确拒绝，不能暗降MSAA或正常输出。
    let fewer = wgpu::Limits {
        max_color_attachments: 4,
        ..exact.clone()
    };
    assert!(super::super::temporal_limits::validate(&fewer, outputs, true).is_err());
    super::super::temporal_limits::validate(&fewer, outputs, false).unwrap();
    // 旧九纹理/十binding配额不足，必须在任何程序或附件创建前拒绝。
    for limits in [
        wgpu::Limits {
            max_sampled_textures_per_shader_stage: 9,
            ..exact.clone()
        },
        wgpu::Limits {
            max_bindings_per_bind_group: 10,
            ..exact.clone()
        },
    ] {
        assert!(super::super::temporal_limits::validate(&limits, outputs, true).is_err());
        super::super::temporal_limits::validate(&limits, outputs, false).unwrap();
    }
    let bytes_short = wgpu::Limits {
        max_color_attachment_bytes_per_sample: 27,
        ..exact
    };
    assert!(super::super::temporal_limits::validate(&bytes_short, outputs, true).is_err());
}
