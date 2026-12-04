//! 完整 PNG 发布合同：尾块写入失败也必须退回错误，精确额度不增限。
use super::*;

#[test]
fn texture_channel_plan_png_iend_requires_every_wire_and_working_byte() {
    let color = png(1, &[1, 2, 3, 255]);
    let request = recipe(TextureAlphaComposition::Replace);
    // 独立列出两种原生载荷：L16 的 2B 和 RGBA16 的 8B；不从生产公式取值。
    // 配方明确选择 Red；RGBA16 的 Alpha=65535 不能冒充所选 Red=0。
    for (alpha, decoded, expected_alpha) in [
        (png16(1, vec![65535], false), 11_u64, 255_u8),
        (png16(1, vec![0, 0, 0, 65535], true), 17_u64, 0_u8),
    ] {
        let limits = TextureChannelLimits {
            max_decoded_bytes: decoded,
            ..Default::default()
        };
        let plan = plan_texture_alpha(&color, &alpha, request, limits).unwrap();
        let output = plan.png_bytes.len() as u64;
        let working = (color.len() + alpha.len()) as u64 + decoded + 4 + output;
        // PNG 规范的固定零长度 IEND，包含 length/type/CRC 共 12B。
        assert!(plan
            .png_bytes
            .ends_with(&[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82,]));
        let exact = TextureChannelLimits {
            max_working_bytes: working,
            max_output_bytes: output,
            ..limits
        };
        let exact_plan = plan_texture_alpha(&color, &alpha, request, exact).unwrap();
        assert_eq!(exact_plan.png_bytes, plan.png_bytes);
        assert_eq!(
            image::load_from_memory(&exact_plan.png_bytes)
                .unwrap()
                .into_rgba8()
                .as_raw(),
            &[1, 2, 3, expected_alpha]
        );
        for missing in 1..=12 {
            assert!(
                plan_texture_alpha(
                    &color,
                    &alpha,
                    request,
                    TextureChannelLimits {
                        max_working_bytes: working - missing,
                        ..exact
                    }
                )
                .is_err(),
                "原生解码 {decoded}B，工作域 IEND 缺 {missing}B 必须拒绝"
            );
            assert!(
                plan_texture_alpha(
                    &color,
                    &alpha,
                    request,
                    TextureChannelLimits {
                        max_output_bytes: output - missing,
                        ..exact
                    }
                )
                .is_err(),
                "原生解码 {decoded}B，wire IEND 缺 {missing}B 必须拒绝"
            );
        }
    }
}
