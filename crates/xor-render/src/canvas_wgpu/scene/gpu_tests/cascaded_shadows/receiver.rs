//! 手写冻结标量黄金核同生产shadow_visibility；不从被测函数生成期望。
use super::{fixture as f, *};
mod encoding;
mod golden;
mod plane;
mod resources;

#[test]
#[ignore = "真实GPU：同生产CSM函数的2/4级选择、双级过渡、远端淡出、覆盖及texel bias"]
fn cascaded_shadow_receiver_transitions_match_frozen_goldens() {
    let ctx = f::context(false);
    let mut observations = Vec::new();
    for cascades in [2, 4] {
        for variant in ["baseline", "receiver-bias", "normal-bias", "outside"] {
            let label = format!("e58-receiver-k{cascades}-{variant}");
            let owner = resources::ReceiverInputs::new(ctx.device(), cascades, variant);
            let actual = encoding::read(&ctx, &owner, variant, &label);
            let expected = golden::expected(cascades, variant);
            f::json(
                &label,
                serde_json::json!({"cascade_count":cascades,"variant":variant,
                "depths":golden::DEPTHS,"actual_words":actual,"expected_words":expected,
                "array_extent":[4,4,cascades],"layer_clears":[0,1,0,0],
                "boundary":"独立受控Depth array和手写参数验证生产FS函数；不是实际fit或完整质量/FPS证据"}),
            );
            observations.push((label, actual, expected));
        }
    }
    // 先完整保存所有受控原件，再严格比较，不用容差掩盖层/边界/数学错误。
    for (label, actual, expected) in observations {
        assert_eq!(actual, expected, "{label}冻结手写GPU黄金");
    }
}
