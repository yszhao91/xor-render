//! 前端源范围与生成诊断的一致性；不能让第三方前端伪造源位置或无界堆积目录。
use super::{GeneratedOrigin, LoweredShader};
use crate::XslDiagnostic;

pub(super) fn validate(
    wgsl: &str,
    origins: &[GeneratedOrigin],
    source: &str,
    filename: &str,
) -> Result<(), XslDiagnostic> {
    let fail = |message| XslDiagnostic::at(source, filename, 0, message);
    if wgsl.len() > crate::MAX_SOURCE_BYTES || origins.len() > 8192 {
        return Err(fail("前端生成源码或位置目录超过共同编译额度"));
    }
    for origin in origins {
        let author = if origin.standard {
            crate::python::standard_source()
        } else {
            source
        };
        if origin.generated_start > origin.generated_end
            || origin.generated_end > wgsl.len()
            || !wgsl.is_char_boundary(origin.generated_start)
            || !wgsl.is_char_boundary(origin.generated_end)
            || origin.source_start > author.len()
            || !author.is_char_boundary(origin.source_start)
        {
            return Err(fail("前端生成位置目录越界或不是UTF-8字符边界"));
        }
    }
    Ok(())
}

pub(super) fn remap(
    lowered: &LoweredShader,
    source: &str,
    filename: &str,
    diagnostic: crate::native_wgsl::NativeWgslDiagnostic,
) -> XslDiagnostic {
    let mut offset = 0;
    for (index, line) in lowered.wgsl.split_inclusive('\n').enumerate() {
        if index + 1 == diagnostic.line {
            offset += line
                .char_indices()
                .nth(diagnostic.column.saturating_sub(1))
                .map_or(line.trim_end_matches(['\r', '\n']).len(), |(byte, _)| byte);
            break;
        }
        offset += line.len();
    }
    remap_offset(
        &lowered.wgsl,
        &lowered.origins,
        source,
        filename,
        offset,
        diagnostic.message,
    )
}

/// 字节偏移与原始范围共用唯一映射；通用Module无需先造Surface诊断再解释行列。
pub(super) fn remap_offset(
    wgsl: &str,
    origins: &[GeneratedOrigin],
    source: &str,
    filename: &str,
    offset: usize,
    message: String,
) -> XslDiagnostic {
    let origin = origins
        .iter()
        .filter(|o| {
            o.generated_start <= offset
                && (offset < o.generated_end || (offset == wgsl.len() && offset == o.generated_end))
        })
        .min_by_key(|o| o.generated_end - o.generated_start);
    match origin {
        Some(o) if o.standard => XslDiagnostic::at(
            crate::python::standard_source(),
            "<xsl.standard>",
            o.source_start,
            message,
        ),
        Some(o) => XslDiagnostic::at(source, filename, o.source_start, message),
        None => XslDiagnostic::at(source, filename, 0, format!("公共Shader编译：{message}")),
    }
}
