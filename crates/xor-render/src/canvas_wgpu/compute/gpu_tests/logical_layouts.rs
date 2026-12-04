//! 规范布局→原Cook/Host的实际GPU数值门；规范quota不冒充物理LDS测量。
mod cases;
mod signature;
use super::{super::*, fixture as f, requests};
use cases::{Case, CASES};
use serde_json::json;
use sha2::{Digest, Sha256};
fn request(case: &Case) -> ComputeDispatchRequest {
    let output_slot = u32::from(case.input.is_some());
    let bytes = case.expected.len() as u64 * 4;
    let mut buffers = Vec::new();
    let mut bindings = Vec::new();
    if let Some(kind) = case.input {
        buffers.push(ComputeBufferInput {
            slot: 0,
            kind,
            size: 64,
            initial: cases::nested_input(),
        });
        bindings.push(ComputeBinding {
            group: 0,
            binding: 0,
            resource: ComputeBindingResource::Buffer {
                buffer_slot: 0,
                offset: 0,
                size: 64,
            },
        });
    }
    buffers.push(ComputeBufferInput {
        slot: output_slot,
        kind: ComputeBufferKind::Storage,
        size: bytes,
        initial: vec![],
    });
    bindings.push(ComputeBinding {
        group: 0,
        binding: output_slot,
        resource: ComputeBindingResource::Buffer {
            buffer_slot: output_slot,
            offset: 0,
            size: bytes,
        },
    });
    ComputeDispatchRequest {
        buffers,
        bindings,
        workgroups: [1; 3],
        readback: vec![ComputeReadRange {
            buffer_slot: output_slot,
            offset: 0,
            size: bytes,
        }],
        ..Default::default()
    }
}
pub(super) fn run() {
    let context = f::context();
    let project = f::Project::new("logical-layout");
    let mut renderer = f::renderer(&context, f::config());
    let base = f::charges(&renderer);
    let align = signature::original_s(CASES[3].source);
    let size = signature::original_s(CASES[4].source);
    assert_eq!(align, size, "两份旧IR同形；不能从它们猜源码align/size");
    assert_eq!(align, (vec![0, 1], 16, 16));
    let mut records = Vec::new();
    for case in CASES {
        let author_path = project.root.join(format!("layout-{}.wgsl", case.name));
        std::fs::write(&author_path, case.source).unwrap();
        std::fs::write(
            project.root.join("Assets/Compute/reverse.wgsl"),
            case.source,
        )
        .unwrap();
        let source = project.cook("wgsl");
        let reflection = source.report().reflection();
        assert_eq!(
            reflection.entries[0].workgroup_storage_bytes,
            Some(case.wg_bytes)
        );
        let limits = context.device().limits();
        assert!(case.wg_bytes <= u64::from(limits.max_compute_workgroup_storage_size));
        // 原Host共同限额核的CPU模型边界，与真实Device值分列，不称设备/LDS实测。
        let cap_negative = if case.wg_bytes > 0 {
            let mut model = limits.clone();
            model.max_compute_workgroup_storage_size = (case.wg_bytes - 1) as u32;
            let error = super::super::layout::reflect(reflection, &model)
                .err()
                .expect("规范quota少1应拒绝");
            assert!(matches!(&error, ComputeError::Invalid(_)));
            model.max_compute_workgroup_storage_size = case.wg_bytes as u32;
            assert!(super::super::layout::reflect(reflection, &model).is_ok());
            Some(error.to_string())
        } else {
            None
        };
        if case.input.is_some() {
            let input = reflection
                .resources
                .iter()
                .find(|r| r.group == 0 && r.binding == 0)
                .unwrap();
            let xor_xsl::shader_module::ShaderModuleResourceKind::Buffer { layout, .. } =
                &input.kind
            else {
                panic!("nested必须是真实Buffer")
            };
            assert_eq!(layout.minimum_size, Some(64));
        }
        let req = request(case);
        let program = renderer
            .prepare_compute_program(
                &source,
                &ComputeProgramRequest {
                    entry: "main".into(),
                    overrides: vec![],
                },
                &req,
            )
            .unwrap();
        let digest = program.digest();
        let min_binding_negative = if case.input.is_some() {
            let mut short = req.clone();
            short.buffers[0].size = 63;
            short.buffers[0].initial.truncate(63);
            short.bindings[0].resource = ComputeBindingResource::Buffer {
                buffer_slot: 0,
                offset: 0,
                size: 63,
            };
            let before = f::charges(&renderer);
            let attempts = f::attempts(&program);
            let error = match renderer.plan_compute(&program, &short) {
                Err(error) => error,
                Ok(_) => panic!("nested真实min64不可绑定63B"),
            };
            assert!(matches!(&error, ComputeError::Invalid(_)));
            assert_eq!(f::attempts(&program), attempts);
            assert_eq!(f::charges(&renderer), before);
            Some(error.to_string())
        } else {
            None
        };
        drop(source);
        let plan = renderer.plan_compute(&program, &req).unwrap();
        assert!(plan.will_execute());
        let mut frame =
            context.create_frame_encoder(Some("WGSL logical layout numerical validation"));
        let ticket = renderer.encode_compute(&mut frame, plan).unwrap();
        let receipt = context.submit_frame(frame.finish()).unwrap();
        let result = f::read(&context, ticket).unwrap();
        assert!(result.executed());
        assert_eq!(result.submission_sequence(), Some(receipt.sequence()));
        assert_eq!(result.buffers().len(), 1);
        let actual = requests::decode(result.buffers()[0].bytes());
        assert_eq!(
            actual, case.expected,
            "全部words都必须符合独立真值表，case={}",
            case.name
        );
        records.push(json!({"case":case.name,"author":author_path,"author_sha256":format!("{:x}",Sha256::digest(case.source.as_bytes())),"expected_words":case.expected,"actual_words":actual,"expected_bytes":case.expected.iter().flat_map(|v|v.to_le_bytes()).collect::<Vec<_>>(),"actual_bytes":result.buffers()[0].bytes(),"input_bytes":req.buffers.iter().map(|b|b.initial.as_slice()).collect::<Vec<_>>(),"normative_workgroup_quota":case.wg_bytes,"actual_device_workgroup_limit":limits.max_compute_workgroup_storage_size,"host_cpu_model_minus_one":cap_negative,"actual_host_min64_binding63_negative":min_binding_negative,"digest":digest,"submission_sequence":receipt.sequence()}));
        drop((result, program));
        assert_eq!(renderer.scene.compute_test_live_programs(), 0);
        assert_eq!(f::charges(&renderer), base);
    }
    project.record("logical-layouts",&json!({"status":"accepted","backend":format!("{:?}",context.adapter().get_info()),"original_s_layout_signature":align,"normative_quota_is_not_measured_physical_LDS":true,"cases":records}));
}
