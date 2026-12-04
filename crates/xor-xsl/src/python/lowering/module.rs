//! Surface/Module只选择根与上下文，同一收集、函数lowering与来源发射。
use super::*;
mod assertions;
mod collect;
mod directives;
mod emission;
mod field_constants;
pub(super) use field_constants::StructureConstants;
mod structures;
impl<'a> Compiler<'a> {
    pub(super) fn lower_module(mut self, suite: &'a [ast::Stmt]) -> Result<LoweredShader> {
        self.collect_module(suite)?;
        self.function("material", Vec::new(), None, true)?;
        if self.functions.contains_key("material_mask") {
            self.mask_context = true;
            // 类型实例键包含真实上下文，保留已编译函数及原共同数量/工作预算。
            self.function("material_mask", Vec::new(), None, true)?;
        }
        let lowered = self.emit_module()?;
        let interface =
            crate::MaterialParameterInterface::new(self.parameters.into_values().collect())
                .map_err(|e| XslDiagnostic::at(self.source, self.filename, 0, e.to_string()))?;
        Ok(LoweredShader {
            wgsl: lowered.wgsl,
            origins: lowered.origins,
            interface: std::sync::Arc::new(interface),
        })
    }
    pub(super) fn lower_executable(mut self, suite: &'a [ast::Stmt]) -> Result<LoweredModule> {
        self.collect_module(suite)?;
        if self.entries.is_empty() {
            return Err(XslDiagnostic::at(
                self.source,
                self.filename,
                0,
                "通用Python Module需要阶段入口（@compute入口、@vertex入口或@fragment入口）；Library入口尚未实现",
            ));
        }
        let entries = self.entries.clone();
        for (name, entry) in entries {
            let args = entry
                .arguments
                .into_iter()
                .map(|p| Value::new("", p.ty))
                .collect();
            self.function(&name, args, None, true)?;
        }
        self.emit_module()
    }
}
