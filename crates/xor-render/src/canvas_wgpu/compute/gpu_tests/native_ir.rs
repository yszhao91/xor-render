//! 实际Cook→Native IR PSO→原计划/共同提交/读回；不创建等效裸Compute替代Host。
mod oracle;
use super::super::*;
use super::{fixture as f, requests};
use serde_json::json;
use sha2::{Digest, Sha256};
pub(super) fn run() {
    let context = f::context();
    let project = f::Project::new("native-ir-anonymous");
    let author = include_str!("native_ir/kernel.wgsl");
    std::fs::write(project.root.join("Assets/Compute/reverse.wgsl"), author).unwrap();
    let source = project.cook("wgsl");
    let padded_resource = source
        .report()
        .reflection()
        .resources
        .iter()
        .find(|resource| resource.group == 0 && resource.binding == 4)
        .expect("原Cook必须保留真实@size资源");
    let xor_xsl::shader_module::ShaderModuleResourceKind::Buffer { layout, .. } =
        &padded_resource.kind
    else {
        panic!("@size输入必须是原Storage buffer");
    };
    assert_eq!(layout.minimum_size, Some(20));
    // byte4的0.25故意不同于byte16的-2.75，压缩成员布局将产生可观察错误。
    let padded_input = [1.5f32, 0.25, 8.0, -16.0, -2.75]
        .into_iter()
        .flat_map(f32::to_le_bytes)
        .collect::<Vec<_>>();
    let mut renderer = f::renderer(&context, f::config());
    let before = f::charges(&renderer);
    let output_bytes = (oracle::WORDS * 4) as u64;
    let request = ComputeDispatchRequest {
        buffers: vec![
            ComputeBufferInput {
                slot: 0,
                kind: ComputeBufferKind::Storage,
                size: 4,
                initial: 5u32.to_le_bytes().to_vec(),
            },
            ComputeBufferInput {
                slot: 1,
                kind: ComputeBufferKind::Storage,
                size: 4,
                initial: (-3i32).to_le_bytes().to_vec(),
            },
            ComputeBufferInput {
                slot: 2,
                kind: ComputeBufferKind::Storage,
                size: output_bytes,
                initial: vec![],
            },
            ComputeBufferInput {
                slot: 3,
                kind: ComputeBufferKind::Storage,
                size: 8,
                initial: [1.5f32, -2.75]
                    .into_iter()
                    .flat_map(f32::to_le_bytes)
                    .collect(),
            },
            ComputeBufferInput {
                slot: 4,
                kind: ComputeBufferKind::Storage,
                size: 20,
                initial: padded_input.clone(),
            },
        ],
        bindings: (0..5)
            .map(|binding| ComputeBinding {
                group: 0,
                binding,
                resource: ComputeBindingResource::Buffer {
                    buffer_slot: binding,
                    offset: 0,
                    size: match binding {
                        2 => output_bytes,
                        3 => 8,
                        4 => 20,
                        _ => 4,
                    },
                },
            })
            .collect(),
        workgroups: [1; 3],
        readback: vec![ComputeReadRange {
            buffer_slot: 2,
            offset: 0,
            size: output_bytes,
        }],
        ..Default::default()
    };
    let program = renderer
        .prepare_compute_program(
            &source,
            &ComputeProgramRequest {
                entry: "main".into(),
                overrides: vec![],
            },
            &request,
        )
        .unwrap();
    let digest = program.digest();
    let layout_signature = program.layout_signature();
    let ir_items = source.report().reflection().ir_items;
    drop(source);
    let plan = renderer.plan_compute(&program, &request).unwrap();
    assert!(plan.will_execute());
    let mut frame = context.create_frame_encoder(Some("Native IR anonymous result mutation"));
    let ticket = renderer.encode_compute(&mut frame, plan).unwrap();
    let receipt = context.submit_frame(frame.finish()).unwrap();
    let result = f::read(&context, ticket).unwrap();
    assert_eq!(result.submission_sequence(), Some(receipt.sequence()));
    assert_eq!(result.buffers().len(), 1);
    assert_eq!(result.buffers()[0].bytes().len(), oracle::WORDS * 4);
    let bytes = result.buffers()[0].bytes();
    let actual = requests::decode(bytes);
    let mut matches = Vec::new();
    for unsigned in [false, true] {
        for signed in [false, true] {
            let expected = oracle::expected(unsigned, signed);
            if actual == expected {
                matches.push((unsigned, signed, expected));
            }
        }
    }
    assert_eq!(
        matches.len(),
        1,
        "全部39词必须匹配一个完整合法CAS分支，不仅检查成功flag：{actual:?}"
    );
    let (unsigned, signed, expected) = matches.pop().unwrap();
    project.record("native-ir",&json!({"backend":format!("{:?}",context.adapter().get_info()),"author_sha256":format!("{:x}",Sha256::digest(author.as_bytes())),"ir_items_before_specialize":ir_items,"digest":digest,"layout_signature":layout_signature,"workgroups":[1,1,1],"initial_unsigned":5,"initial_signed":-3,"input_floats":[1.5,-2.75],"padded_input_bytes":padded_input,"padded_field_offsets":{"a":0,"b":16},"padded_storage_minimum_size":20,"unsigned_exchanged":unsigned,"signed_exchanged":signed,"actual_words":actual,"expected_words":expected,"actual_bytes":bytes,"expected_bytes":expected.iter().flat_map(|v|v.to_le_bytes()).collect::<Vec<_>>(),"submission_sequence":receipt.sequence(),"prepare_cpu_ns":renderer.diagnostics().scene_programs.frame_preparation_cpu_ns,"clone_heap_peak":"unmeasured"}));
    drop((result, program));
    assert_eq!(renderer.scene.compute_test_live_programs(), 0);
    assert_eq!(f::charges(&renderer), before);
}
