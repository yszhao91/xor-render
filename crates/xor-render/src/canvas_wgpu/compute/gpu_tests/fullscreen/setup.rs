//! 增补门只共用原作者/golden与公共Host装配，不写等效GPU管线。
use super::*;
use crate::canvas_wgpu::compute::fullscreen::test_access::{self, PlanProbe};
use crate::canvas_wgpu::{
    ComputeReadback, ComputeTicket, PreparedFullscreenProgram, WgpuCanvasRenderer,
};
use std::sync::Arc;
pub(super) fn resources(case: &Value) -> ComputeDispatchRequest {
    inputs(
        [
            case["extent"][0].as_u64().unwrap() as u32,
            case["extent"][1].as_u64().unwrap() as u32,
        ],
        bytes(&case["uniform_16_bytes"]),
    )
}
pub(super) fn reads(case: &Value) -> [ComputeTextureReadRange; 2] {
    [10, 20].map(|slot| ComputeTextureReadRange {
        texture_slot: slot,
        mip: 0,
        origin: [0; 3],
        extent: [
            case["extent"][0].as_u64().unwrap() as u32,
            case["extent"][1].as_u64().unwrap() as u32,
            1,
        ],
    })
}
pub(super) fn request<'a>(
    resources: &'a ComputeDispatchRequest,
    reads: &'a [ComputeTextureReadRange],
    case: &Value,
) -> FullscreenSequenceRequest<'a> {
    FullscreenSequenceRequest {
        resources: resources.into(),
        readback: reads,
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
    }
}
pub(super) fn program_request(entry: &str) -> FullscreenProgramRequest {
    FullscreenProgramRequest {
        vertex_entry: "vs".into(),
        fragment_entry: entry.into(),
        overrides: vec![],
        color_format: ComputeTextureFormat::Rgba16Float,
    }
}
pub(super) fn prepare(
    renderer: &mut WgpuCanvasRenderer,
    source: &xor_asset::shader_module_asset::CookedShaderModule,
    resources: &ComputeDispatchRequest,
) -> Vec<PreparedFullscreenProgram> {
    [("fs_pattern", vec![]), ("fs_transform", bindings())]
        .into_iter()
        .map(|(entry, actual)| {
            renderer
                .prepare_fullscreen_program(
                    source,
                    &program_request(entry),
                    &actual,
                    resources.into(),
                )
                .unwrap()
        })
        .collect()
}
pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    ctx: &Arc<xor_gpu::GpuContext>,
    programs: &[PreparedFullscreenProgram],
    case: &Value,
    label: &str,
) -> (xor_gpu::GpuFrameEncoder, ComputeTicket, PlanProbe) {
    let resources = resources(case);
    let reads = reads(case);
    let request = request(&resources, &reads, case);
    let plan = renderer
        .plan_fullscreen_sequence(programs, &request)
        .unwrap();
    assert_eq!((plan.pass_count(), plan.draw_count()), (2, 2));
    let probe = test_access::plan(&plan);
    let mut frame = ctx.create_frame_encoder(Some(label));
    let ticket = renderer
        .encode_fullscreen_sequence(&mut frame, plan)
        .unwrap();
    // 源Vec/请求在返回时已drop；Ticket不允许借这些CPU字节。
    (frame, ticket, probe)
}
pub(super) fn verify(result: &ComputeReadback, case: &Value, sequence: u64) -> Value {
    assert!(result.executed());
    assert_eq!(result.submission_sequence(), Some(sequence));
    assert_eq!(result.textures().len(), 2);
    let expected = [
        bytes(&case["expected_pass0_bytes"]),
        bytes(&case["expected_pass1_bytes"]),
    ];
    for (i, t) in result.textures().iter().enumerate() {
        assert_eq!(t.slot(), [10, 20][i]);
        assert_eq!(t.bytes(), expected[i].as_slice());
    }
    json!({"extent":case["extent"],"uniform_bytes":case["uniform_16_bytes"],"actual_pass0_bytes":result.textures()[0].bytes(),"actual_pass1_bytes":result.textures()[1].bytes(),"expected_pass0_bytes":expected[0],"expected_pass1_bytes":expected[1],"submission_sequence":sequence})
}
