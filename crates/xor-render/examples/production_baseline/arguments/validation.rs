//! 工作量边界和HDR稳态采样前置，不读取用户文件或启动设备。
use super::{Arguments, ChangeCase, EnvironmentChoice};
pub(super) fn validate(parsed: &Arguments) -> Result<(), String> {
    if !(1..=1_000_000).contains(&parsed.instances)
        || !(1..=4096).contains(&parsed.material_variants)
        || !(8..=256).contains(&parsed.frames)
        || parsed.warmup > 64
        || !(64..=1024).contains(&parsed.size)
        || parsed.width.is_some_and(|n| !(64..=4096).contains(&n))
        || parsed.height.is_some_and(|n| !(64..=4096).contains(&n))
        || !(1..=2).contains(&parsed.views)
        || !(1..=3).contains(&parsed.deferred_frames)
        || parsed.visible_percent.is_some_and(|p| p > 100)
        || parsed.update_percent > 100
        || parsed.local_lights > 4096
    {
        return Err(
            "边界：实例 1..1000000，材质数值变体 1..4096，局部灯 0..4096，采样帧 8..256，预热 0..64，size 64..1024，显式宽/高 64..4096，视口 1或2，延迟提交帧数 1..3，可见/更新比例 0..100"
                .into(),
        );
    }
    if parsed.light_depth && (parsed.local_lights < 5 || parsed.instance_attributes) {
        return Err("深度灯基线要求至少5灯和Storage实例路径".into());
    }
    if parsed.light_directory && !parsed.light_depth {
        return Err("目录对照必须显式指定--light-depth；未启用深度时不测隐藏工作".into());
    }
    if parsed.local_lights > 0 && (parsed.visible_percent.is_some() || parsed.force_rebuild) {
        return Err("局部灯场景使用固定分层几何，不接受可见率或强制重装对照".into());
    }
    if parsed.delta
        && !matches!(
            parsed.case,
            ChangeCase::Selection | ChangeCase::Transform | ChangeCase::Material
        )
    {
        return Err("Delta 基线当前只支持 selection/transform/material".into());
    }

    if parsed.environment == EnvironmentChoice::Hdr {
        let path = parsed
            .environment_source
            .as_deref()
            .ok_or("HDR环境必须指定--environment-source真实.hdr文件")?;
        if !path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case("hdr"))
        {
            return Err("环境源只接受.hdr文件".into());
        }
        if parsed.warmup < parsed.deferred_frames + 1 {
            return Err(
                "HDR稳态预热至少为deferred-frames+1，先实际提交/poll再观察CookReady".into(),
            );
        }
    } else if parsed.environment_source.is_some() {
        return Err("--environment-source仅用于hdr模式，避免未使用源的隐藏准备成本".into());
    }
    Ok(())
}
