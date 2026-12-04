//! 原Cook→新Graphics Host→实际图→共同submit→原Ticket整图读回；无裸等效管线。
mod async_loss;
mod lifecycle;
mod setup;
mod transactions;
use super::{super::*, fixture as f};
use crate::canvas_wgpu::{
    FullscreenPassRequest, FullscreenProgramRequest, FullscreenSequenceRequest,
    ShaderResourceInputs,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
fn bytes(v: &Value) -> Vec<u8> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|v| u8::try_from(v.as_u64().unwrap()).unwrap())
        .collect()
}
fn rect(v: &Value) -> [u32; 4] {
    std::array::from_fn(|i| v[i].as_u64().unwrap() as u32)
}
fn bindings() -> Vec<ComputeBinding> {
    vec![
        ComputeBinding {
            group: 0,
            binding: 0,
            resource: ComputeBindingResource::Texture {
                texture_slot: 10,
                view: ComputeTextureView {
                    dimension: ComputeTextureViewDimension::D2,
                    base_mip: 0,
                    mip_count: 1,
                    base_layer: 0,
                    layer_count: 1,
                },
            },
        },
        ComputeBinding {
            group: 0,
            binding: 1,
            resource: ComputeBindingResource::Buffer {
                buffer_slot: 1,
                offset: 0,
                size: 16,
            },
        },
    ]
}
fn inputs(extent: [u32; 2], uniform: Vec<u8>) -> ComputeDispatchRequest {
    ComputeDispatchRequest {
        buffers: vec![ComputeBufferInput {
            slot: 1,
            kind: ComputeBufferKind::Uniform,
            size: 16,
            initial: uniform,
        }],
        textures: [10, 20]
            .into_iter()
            .map(|slot| ComputeTextureInput {
                slot,
                dimension: ComputeTextureDimension::D2,
                format: ComputeTextureFormat::Rgba16Float,
                extent: [extent[0], extent[1], 1],
                mips: vec![vec![]],
            })
            .collect(),
        ..Default::default()
    }
}
pub(super) fn run() {
    let context = f::context();
    let project = f::Project::new("fullscreen-sequence");
    let author = include_str!("../fullscreen/fixtures/two_pass.wgsl");
    std::fs::write(project.root.join("Assets/Compute/reverse.wgsl"), author).unwrap();
    let source = project.cook("wgsl");
    let golden: Value = serde_json::from_str(include_str!("fullscreen_expected.json")).unwrap();
    let mut renderer = f::renderer(&context, f::config());
    let buffers = renderer.scene.compute_resource_budget();
    let targets = renderer.scene.capture_resource_budget();
    let first = &golden["numeric_cases"][0];
    let resources = inputs([7, 5], bytes(&first["uniform_16_bytes"]));
    let mut programs = Vec::new();
    for (entry, actual) in [("fs_pattern", vec![]), ("fs_transform", bindings())] {
        programs.push(
            renderer
                .prepare_fullscreen_program(
                    &source,
                    &FullscreenProgramRequest {
                        vertex_entry: "vs".into(),
                        fragment_entry: entry.into(),
                        overrides: vec![],
                        color_format: ComputeTextureFormat::Rgba16Float,
                    },
                    &actual,
                    ShaderResourceInputs::from(&resources),
                )
                .unwrap(),
        );
    }
    assert_eq!(renderer.scene.compute_test_live_programs(), 2);
    let digests = programs.iter().map(|p| p.digest()).collect::<Vec<_>>();
    drop(source);
    let mut records = Vec::new();
    for case in golden["numeric_cases"].as_array().unwrap() {
        let extent = [
            case["extent"][0].as_u64().unwrap() as u32,
            case["extent"][1].as_u64().unwrap() as u32,
        ];
        let resources = inputs(extent, bytes(&case["uniform_16_bytes"]));
        let reads = [10, 20].map(|slot| ComputeTextureReadRange {
            texture_slot: slot,
            mip: 0,
            origin: [0; 3],
            extent: [extent[0], extent[1], 1],
        });
        let req = FullscreenSequenceRequest {
            resources: (&resources).into(),
            readback: &reads,
            passes: vec![
                FullscreenPassRequest {
                    bindings: vec![],
                    target_slot: 10,
                    scissor: Some(rect(&case["rects"]["pass0_scissor"])),
                    clear: [0.125, 0.25, 0.5, 1.],
                },
                FullscreenPassRequest {
                    bindings: bindings(),
                    target_slot: 20,
                    scissor: Some(rect(&case["rects"]["pass1_scissor"])),
                    clear: [0.75, 0.125, 0.25, 1.],
                },
            ],
        };
        let plan = renderer.plan_fullscreen_sequence(&programs, &req).unwrap();
        assert_eq!(plan.pass_count(), 2);
        assert_eq!(plan.draw_count(), 2);
        let mut frame = context.create_frame_encoder(Some("author Graphics postprocess sequence"));
        let ticket = renderer
            .encode_fullscreen_sequence(&mut frame, plan)
            .unwrap();
        let receipt = context.submit_frame(frame.finish()).unwrap();
        let result = f::read(&context, ticket).unwrap();
        assert!(result.executed());
        assert_eq!(result.submission_sequence(), Some(receipt.sequence()));
        assert_eq!(result.textures().len(), 2);
        let expected = [
            bytes(&case["expected_pass0_bytes"]),
            bytes(&case["expected_pass1_bytes"]),
        ];
        for (i, t) in result.textures().iter().enumerate() {
            assert_eq!(t.slot(), [10, 20][i]);
            assert_eq!(
                t.bytes(),
                expected[i].as_slice(),
                "整图所有texel及clear护区必须逐字节相等"
            );
        }
        assert_eq!(renderer.scene.compute_test_live_programs(), 2);
        assert_eq!(
            programs.iter().map(|p| p.digest()).collect::<Vec<_>>(),
            digests
        );
        records.push(json!({"extent":extent,"uniform_bytes":case["uniform_16_bytes"],"rects":case["rects"],"actual_pass0_bytes":result.textures()[0].bytes(),"actual_pass1_bytes":result.textures()[1].bytes(),"expected_pass0_bytes":expected[0],"expected_pass1_bytes":expected[1],"submission_sequence":receipt.sequence(),"psos":2}));
    }
    // 单个fullscreen也复用同handle执行，不能把数组长度2误当公共能力边界。
    let case = &golden["numeric_cases"][0];
    let mut resources = inputs([7, 5], Vec::new());
    resources.buffers.clear();
    resources.textures.truncate(1);
    let reads = [ComputeTextureReadRange {
        texture_slot: 10,
        mip: 0,
        origin: [0; 3],
        extent: [7, 5, 1],
    }];
    let req = FullscreenSequenceRequest {
        resources: (&resources).into(),
        readback: &reads,
        passes: vec![FullscreenPassRequest {
            bindings: vec![],
            target_slot: 10,
            scissor: Some(rect(&case["rects"]["pass0_scissor"])),
            clear: [0.125, 0.25, 0.5, 1.],
        }],
    };
    let plan = renderer
        .plan_fullscreen_sequence(&programs[..1], &req)
        .unwrap();
    assert_eq!(plan.pass_count(), 1);
    assert_eq!(plan.draw_count(), 1);
    let mut frame = context.create_frame_encoder(Some("single author fullscreen"));
    let ticket = renderer
        .encode_fullscreen_sequence(&mut frame, plan)
        .unwrap();
    let receipt = context.submit_frame(frame.finish()).unwrap();
    let result = f::read(&context, ticket).unwrap();
    assert_eq!(result.textures().len(), 1);
    assert_eq!(result.submission_sequence(), Some(receipt.sequence()));
    let expected = bytes(&case["expected_pass0_bytes"]);
    assert_eq!(result.textures()[0].bytes(), expected.as_slice());
    records.push(json!({"kind":"single","passes":1,"draws":1,"actual_pass0_bytes":result.textures()[0].bytes(),"expected_pass0_bytes":expected,"submission_sequence":receipt.sequence()}));
    drop(result);
    let lifecycle = lifecycle::run(&context, &project, &mut renderer, programs, &golden);
    let transactions = transactions::run(&context, &project, &golden);
    project.record("fullscreen-sequence",&json!({"status":"accepted","backend":format!("{:?}",context.adapter().get_info()),"author_sha256":format!("{:x}",Sha256::digest(author.as_bytes())),"cases":records,"lifecycle":lifecycle,"transactions":transactions,"prepared_digests":digests,"target_idle_cache_bytes":targets.used_bytes(),"gpu_timestamp":"unmeasured"}));
    assert_eq!(renderer.scene.compute_test_live_programs(), 0);
    // 附件闲置缓存仍收费；Renderer结束后才断言原账本全部退款。
    drop(renderer);
    assert_eq!(buffers.used_bytes(), 0);
    assert_eq!(targets.used_bytes(), 0);
}
