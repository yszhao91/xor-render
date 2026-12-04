//! 唯一WGSL与来源范围发射；结构/global/function均保作者偏移。
use super::*;
impl Compiler<'_> {
    pub(super) fn emit_module(&mut self) -> Result<LoweredModule> {
        let mut lines = std::mem::take(&mut self.directive_lines);
        for structure in self.structures.values() {
            lines.push(Line {
                text: format!("struct {} {{", structure.name),
                offset: structure.offset,
                standard: false,
            });
            for (i, (_, ty)) in structure.fields.iter().enumerate() {
                lines.push(Line {
                    text: format!(
                        "{}m{i}: {},",
                        structure.field_attributes[i].wgsl(),
                        ty.wgsl()
                    ),
                    offset: structure.field_offsets[i],
                    standard: false,
                });
            }
            lines.push(Line {
                text: "}".into(),
                offset: structure.offset,
                standard: false,
            });
        }
        lines.append(&mut self.global_lines);
        lines.append(&mut self.output);
        let mut wgsl = String::new();
        let mut origins = Vec::new();
        for line in lines {
            let start = wgsl.len();
            wgsl.push_str(&line.text);
            wgsl.push('\n');
            origins.push(GeneratedOrigin {
                generated_start: start,
                generated_end: wgsl.len(),
                source_start: line.offset,
                standard: line.standard,
            });
        }
        if wgsl.len() > crate::MAX_SOURCE_BYTES {
            return Err(XslDiagnostic::at(
                self.source,
                self.filename,
                0,
                "生成模块超过64KiB共同源码预算",
            ));
        }
        Ok(LoweredModule { wgsl, origins })
    }
}
