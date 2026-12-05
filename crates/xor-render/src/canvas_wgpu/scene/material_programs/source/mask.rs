//! 作者硬遮罩在真实片元中只依赖原始 UV0；主图、表面附件与投影共享同一入口。
use super::{super::directory::error, generate::check_capacity, ProgramShaderSource};
use crate::canvas_wgpu::CanvasRenderError;
use xor_asset::CompiledMaterialProgram;

pub(in crate::canvas_wgpu::scene) fn program_has_mask(program: &CompiledMaterialProgram) -> bool {
    program
        .as_wgsl()
        .is_some_and(|native| native.mask().is_some())
}

pub(super) fn append(
    program: &CompiledMaterialProgram,
    host: &mut String,
) -> Result<bool, CanvasRenderError> {
    let Some(mask) = program.as_wgsl().and_then(|native| native.mask()) else {
        return Ok(false);
    };
    let wrapper = format!(
        r#"
fn xsl_effective_hard_mask(material: MaterialParams, inherited: f32, uv: vec2<f32>) -> f32 {{
    if material.flags.w < 0.0 || material.coverage.x != 0u {{ return inherited; }}
    let value = {}(uv);
    if (bitcast<u32>(value) & 0x7f800000u) == 0x7f800000u {{ return -1.0; }}
    return clamp(value, 0.0, 1.0);
}}
"#,
        mask.function
    );
    let extra = mask
        .source
        .len()
        .checked_add(wrapper.len() + 1)
        .ok_or_else(|| error("作者遮罩源码容量溢出"))?;
    check_capacity(host.len(), extra)?;
    host.try_reserve(extra)
        .map_err(|_| error("作者遮罩源码无法分配"))?;
    host.push('\n');
    host.push_str(&mask.source);
    host.push_str(&wrapper);
    Ok(true)
}

/// 宿主可已接好面积覆盖。只在选中的真实入口内替换覆盖值，保留原过滤和阈值。
pub(super) fn patch_coverage(
    host: &mut String,
    start: usize,
    args: &str,
) -> Result<(), CanvasRenderError> {
    let body = &host[start..];
    let end = body
        .find("\n}")
        .ok_or_else(|| error("作者遮罩片元入口未结束"))?;
    let mut edit = None;
    for function in ["material_mask_opacity", "material_coverage_opacity"] {
        let call = format!("{function}(material, {args})");
        let anchor = format!("let coverage = {call};");
        for (offset, _) in body[..end].match_indices(&anchor) {
            let start = start + offset;
            let replacement =
                format!("let coverage = xsl_effective_hard_mask(material, {call}, input.uv.xy);");
            if edit
                .replace((start..start + anchor.len(), replacement))
                .is_some()
            {
                return Err(error("作者遮罩片元覆盖接点重复"));
            }
        }
    }
    let (range, replacement) = edit.ok_or_else(|| error("作者遮罩缺少真实片元覆盖接点"))?;
    host.replace_range(range, &replacement);
    Ok(())
}

pub(in crate::canvas_wgpu::scene) fn mask_source(
    program: &CompiledMaterialProgram,
    mut host: String,
) -> Result<ProgramShaderSource, CanvasRenderError> {
    let start = host
        .find("fn fs_shadow_mask(")
        .ok_or_else(|| error("作者遮罩缺少真实阴影片元入口"))?;
    patch_coverage(&mut host, start, "shadow_sample, input.alpha")?;
    if !append(program, &mut host)? {
        return Err(error("投影程序缺少独立遮罩根"));
    }
    Ok(ProgramShaderSource::mask_only(host, program.digest()))
}
