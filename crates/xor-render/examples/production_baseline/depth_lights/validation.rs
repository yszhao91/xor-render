//! 请求、图声明与本帧实际API工作量同时核对，兼容旧算法且不漏新目录成本。
use crate::{arguments::Arguments, light_stages};
use xor_render::production::{GpuFrameTiming, ProductionFrameDiagnostics, ProductionPass};

pub(in crate::runner) fn validate(
    args: &Arguments,
    frame: &ProductionFrameDiagnostics,
) -> Result<(), String> {
    if args.local_lights == 0 {
        return Ok(());
    }
    let lights = frame.local_lighting;
    if lights.source_local_lights as usize != args.local_lights
        || lights.depth_clustering != args.light_depth
        || lights.depth_slices != if args.light_depth { 32 } else { 0 }
        || (args.local_lights > 4 && !lights.forward_plus)
    {
        return Err("灯基线实际生产路径与请求合同不符，拒绝发布对照".into());
    }
    let mut entries = [0_u32; 4];
    let mut dispatches = [0_u32; 4];
    for timing in &frame.cpu_pass_timings {
        let stage = if timing.pass == ProductionPass::LocalLightTiles {
            Some(0)
        } else {
            light_stages::directory_stage(timing.pass).map(|i| i + 1)
        };
        if let Some(stage) = stage {
            entries[stage] += 1;
            dispatches[stage] += timing.work.compute_dispatches;
        }
    }
    // 原≤4灯可合法走Attributes/Uniform而不装配Tiles，不强制改变旧降级路线。
    if args.local_lights <= 4 {
        if lights.compute_dispatches != 0
            || dispatches.iter().any(|n| *n != 0)
            || entries[1..].iter().any(|n| *n != 0)
        {
            return Err("四灯Uniform路线不能混入实际目录分派".into());
        }
        return Ok(());
    }
    if entries[0] != 1
        || !frame.passes.contains(&ProductionPass::LocalLightTiles)
        || dispatches[0] != args.views
        || lights.compute_dispatches != dispatches.iter().sum::<u32>()
    {
        return Err("灯Tiles必须逐view实际分派；总分派必须等于同帧已声明灯阶段的work之和".into());
    }
    let [count, scan, scatter] = [dispatches[1], dispatches[2], dispatches[3]];
    if count == 0 {
        if entries[1..].iter().any(|n| *n != 0) || scan != 0 || scatter != 0 {
            return Err("未使用目录时不能夹带空目录阶段或未配对分派".into());
        }
    } else {
        // Scan包括全部层和carry；不假定固定单分派，也不把Dense/预算回退当错。
        if !args.light_depth
            || !args.light_directory
            || count > args.views
            || scatter != count
            || scan < count
            || scan > count * 11
            || !(scan - count).is_multiple_of(2)
            || entries[1..].iter().any(|n| *n != 1)
            || (0..3).any(|i| {
                !frame
                    .passes
                    .iter()
                    .any(|pass| light_stages::directory_stage(*pass) == Some(i))
            })
        {
            return Err("真实目录Count/Scan/Scatter必须完整配对并与已声明图阶段一致".into());
        }
    }
    Ok(())
}

/// 新旧二进制都按同一帧实际声明验证GPU样本，不默默丢掉目录成本样本。
pub(in crate::runner) fn validate_gpu(
    args: &Arguments,
    frame: &ProductionFrameDiagnostics,
    gpu: &GpuFrameTiming,
) -> Result<(), String> {
    if args.local_lights == 0 {
        return Ok(());
    }
    if frame.frame_index != gpu.frame_index
        || frame
            .passes
            .iter()
            .filter(|pass| {
                light_stages::is_light_pass(**pass) || **pass == ProductionPass::HdrForward
            })
            .any(|pass| {
                gpu.passes
                    .iter()
                    .filter(|sample| sample.pass == *pass)
                    .count()
                    != 1
            })
    {
        return Err("灯Compute/HDR同帧GPU查询必须完整且各有唯一样本，拒绝发布部分成本".into());
    }
    Ok(())
}
