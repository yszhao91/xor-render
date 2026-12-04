use super::{fixture as f, requests};
use serde_json::json;
use sha2::{Digest, Sha256};
pub(super) fn run() {
    let context = f::context();
    let mut renderer = f::renderer(&context, f::config());
    let project = f::Project::new("matrix");
    let baseline = f::charges(&renderer);
    let mut cases = vec![];
    for extension in ["xsl", "wgsl"] {
        let cooked = project.cook(extension);
        for gain in [3, 5] {
            let program = f::prepared(&mut renderer, &cooked, gain);
            let live = renderer.scene.compute_test_live_programs();
            for count in [0, 1, 8, 19] {
                let (request, prefix) = requests::guarded(
                    count,
                    u32::MAX,
                    context
                        .device()
                        .limits()
                        .min_storage_buffer_offset_alignment,
                );
                let before = f::attempts(&program);
                let plan = renderer.plan_compute(&program, &request).unwrap();
                assert_eq!(plan.will_execute(), count != 0);
                let during = f::charges(&renderer);
                let mut frame = context.create_frame_encoder(Some("Compute Host matrix"));
                let ticket = renderer.encode_compute(&mut frame, plan).unwrap();
                let sequence = if count == 0 {
                    drop(frame);
                    None
                } else {
                    Some(context.submit_frame(frame.finish()).unwrap().sequence())
                };
                let result = f::read(&context, ticket).unwrap();
                assert_eq!(result.executed(), count != 0);
                assert_eq!(result.submission_sequence(), sequence);
                let actual = if count == 0 {
                    assert!(result.buffers().is_empty());
                    assert_eq!(before, f::attempts(&program));
                    vec![]
                } else {
                    assert_eq!(result.buffers().len(), 1);
                    assert_eq!(result.buffers()[0].slot(), 2);
                    assert_eq!(result.buffers()[0].offset(), 0);
                    requests::decode(result.buffers()[0].bytes())
                };
                let expected = if count == 0 {
                    vec![]
                } else {
                    requests::expected_guarded(count, gain, u32::MAX, prefix)
                };
                assert_eq!(actual, expected, "语言{extension} N{count} G{gain}");
                let raw = if count == 0 {
                    vec![]
                } else {
                    result.buffers()[0].bytes().to_vec()
                };
                cases.push(json!({"language":extension,"count":count,"gain":gain,"workgroups":request.workgroups,"executed":result.executed(),"sequence":sequence,"actual":actual,"expected":expected,"sha256":format!("{:x}",Sha256::digest(&raw)),"charges_during":during}));
                drop(result);
                assert_eq!(
                    f::charges(&renderer),
                    baseline,
                    "GPU完成且CPU结果释放后精确退款"
                );
                assert_eq!(
                    renderer.scene.compute_test_live_programs(),
                    live,
                    "相同Prepared handle不新建PSO"
                );
            }
            drop(program);
            assert_eq!(renderer.scene.compute_test_live_programs(), 0);
        }
    }
    project.record("matrix",&json!({"backend":format!("{:?}",context.adapter().get_info()),"cases":cases,"final_charges":f::charges(&renderer)}));
}
