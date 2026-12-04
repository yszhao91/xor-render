//! 真Mesh数据/两种IB/深度遮挡；原Cook→公共Graphics Host→同Frame→完整读回。
use super::{super::*, fixture as f};
use serde_json::{json, Value};
mod setup;
pub(super) fn run() {
    let context = f::context();
    let project = f::Project::new("graphics-mesh-depth");
    let cases: Value = serde_json::from_str(include_str!("graphics/mesh_cases.json")).unwrap();
    let mut renderer = f::renderer(&context, f::config());
    let mut records = Vec::new();
    for (extension, author) in [
        ("wgsl", include_str!("graphics/mesh.wgsl")),
        ("xsl", include_str!("graphics/mesh.xsl")),
    ] {
        std::fs::write(
            project
                .root
                .join(format!("Assets/Compute/reverse.{extension}")),
            author,
        )
        .unwrap();
        let cooked = project.cook(extension);
        let matching = cases["cases"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["language"] == extension)
            .collect::<Vec<_>>();
        let (buffers, textures) = setup::resources(matching[0]);
        let depth = renderer
            .prepare_graphics_program(
                &cooked,
                &setup::program(true),
                &[],
                ShaderResourceInputs {
                    buffers: &buffers,
                    textures: &textures,
                    samplers: &[],
                },
            )
            .unwrap();
        let no_depth = renderer
            .prepare_graphics_program(
                &cooked,
                &setup::program(false),
                &[],
                ShaderResourceInputs {
                    buffers: &buffers,
                    textures: &textures,
                    samplers: &[],
                },
            )
            .unwrap();
        assert_ne!(
            depth.digest(),
            no_depth.digest(),
            "真实depth状态须进PSO身份"
        );
        for case in matching {
            let prepared = if case["mode"] == "no_depth" {
                &no_depth
            } else {
                &depth
            };
            let mut pass = setup::pass();
            if case["mode"] == "no_depth" {
                pass.depth_clear = None;
            }
            if case["mode"] == "reverse" {
                pass.draws.reverse();
            }
            let (buffers, textures) = setup::resources(case);
            let reads = [ComputeTextureReadRange {
                texture_slot: 100,
                mip: 0,
                origin: [0; 3],
                extent: textures[0].extent,
            }];
            let r = GraphicsSequenceRequest {
                resources: ShaderResourceInputs {
                    buffers: &buffers,
                    textures: &textures,
                    samplers: &[],
                },
                readback: &reads,
                passes: vec![pass],
            };
            let plan = renderer
                .plan_graphics_sequence(std::slice::from_ref(prepared), &r)
                .unwrap();
            let counts = (plan.pass_count(), plan.draw_count());
            assert_eq!(counts, (1, 3));
            let mut frame = context.create_frame_encoder(Some("true VBO/IBO Depth32Float"));
            let ticket = renderer.encode_graphics_sequence(&mut frame, plan).unwrap();
            let receipt = context.submit_frame(frame.finish()).unwrap();
            let result = f::read(&context, ticket).unwrap();
            assert!(result.executed());
            assert_eq!(result.submission_sequence(), Some(receipt.sequence()));
            assert_eq!(result.textures().len(), 1);
            let expected = setup::bytes(&case["expected_texture_bytes"]);
            assert_eq!(result.textures()[0].bytes(), expected.as_slice());
            let before = f::charges(&renderer);
            let mut bad_buffers = buffers.clone();
            bad_buffers[0].kind = ComputeBufferKind::Storage;
            let bad = GraphicsSequenceRequest {
                resources: ShaderResourceInputs {
                    buffers: &bad_buffers,
                    textures: &textures,
                    samplers: &[],
                },
                ..r.clone()
            };
            let error = match renderer.plan_graphics_sequence(std::slice::from_ref(prepared), &bad)
            {
                Err(ComputeError::Invalid(message)) => {
                    assert_eq!(message, "VB/IB用途、切片字节范围或对齐不合法");
                    ComputeError::Invalid(message).to_string()
                }
                Err(other) => panic!("错误Owner不属于VB/IB用途门：{other}"),
                Ok(_) => panic!("VB用途伪装应在分配之前拒绝"),
            };
            assert_eq!(f::charges(&renderer), before);
            records.push(json!({"language":extension,"extent":case["extent"],"mode":case["mode"],"arguments":case["arguments"],
                "source_proof":cooked.report().source_proof(),"target_naga_bits":cooked.report().target().naga29_bits(),
                "actual_texture_bytes":result.textures()[0].bytes(),"expected_texture_bytes":expected,
                "submission_sequence":receipt.sequence(),"actual_pass_count":counts.0,"actual_draw_count":counts.1,
                "expected_invalid_usage_error":error,"charges_before_refusal":before,"charges_after_refusal":f::charges(&renderer)}));
        }
    }
    project.record("graphics-mesh-depth",&json!({"cases":records,"adapter":format!("{:?}",context.adapter().get_info()),
        "scope":"true VB/IB U16/U32, signed base, three draws, Depth32Float, same Prepared extent reuse; no MRT/MSAA/Scene post"}));
}
