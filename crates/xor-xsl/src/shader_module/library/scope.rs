//! 真实入口范围和调用闭包均从同一作者 IR 读取。
use super::*;
use crate::shader_module::{control_flow, link};
use std::collections::BTreeSet;

pub(super) struct Endpoint<'a> {
    pub name: &'a str,
    stage: naga::ShaderStage,
    groups: [u32; 3],
}

pub(super) fn entries<'a>(
    consumer: &'a CompiledShaderModule,
    file: &str,
    declared: Option<(&str, ShaderLibraryEntryStage)>,
) -> Result<Vec<Endpoint<'a>>, ShaderModuleDiagnostic> {
    let points = &consumer._module.entry_points;
    let fail = |reason: String| {
        ShaderModuleDiagnostic::at(
            consumer.source(),
            file,
            0,
            ShaderModuleDiagnosticKind::Stage,
            reason,
        )
    };
    if let Some((name, stage)) = declared {
        let entries = consumer
            .reflection()
            .entries
            .iter()
            .map(|entry| (entry.name.as_str(), entry.stage));
        if !stage.matches_entries(name, entries) {
            let required = match stage {
                ShaderLibraryEntryStage::Compute => "单个指定的 Compute 入口",
                ShaderLibraryEntryStage::Vertex => {
                    "同一 WGSL 的指定 Vertex 入口和一个 Fragment 入口"
                }
                ShaderLibraryEntryStage::Fragment => {
                    "同一 WGSL 的一个 Vertex 入口和指定 Fragment 入口"
                }
            };
            return Err(fail(format!("Library 绑定需要{required}：{name}")));
        }
    } else if points.len() != 1 {
        return Err(fail("首版Library消费要求恰好一个真实阶段".into()));
    }
    Ok(points
        .iter()
        .map(|entry| Endpoint {
            name: &entry.name,
            stage: entry.stage,
            groups: entry.workgroup_size,
        })
        .collect())
}

pub(super) fn check_endpoints(
    module: &naga::Module,
    expected: &[Endpoint<'_>],
) -> Result<(), &'static str> {
    let output = &module.entry_points;
    if output.len() != expected.len()
        || !output.iter().zip(expected).all(|(actual, original)| {
            actual.name == original.name
                && actual.stage == original.stage
                && actual.workgroup_size == original.groups
        })
    {
        return Err("Library链接改变了原入口、阶段或工作组目录");
    }
    Ok(())
}

pub(super) fn check_reachable_bindings(
    consumer: &CompiledShaderModule,
    filename: &str,
    name: &str,
    bindings: &[link::FunctionBind],
) -> Result<(), ShaderModuleDiagnostic> {
    let module = &consumer._module;
    let replaced = bindings
        .iter()
        .map(|binding| binding.import.handle)
        .collect::<BTreeSet<_>>();
    for entry in &module.entry_points {
        let expected = entry.name == name;
        let found = reachable(module, &entry.function.body, &replaced);
        if let Some(binding) = bindings
            .iter()
            .find(|binding| found[binding.import.handle.index()] != expected)
        {
            let handle = binding.import.handle;
            let offset = module
                .functions
                .get_span(handle)
                .to_range()
                .map_or(0, |span| span.start);
            let placeholder = module.functions[handle]
                .name
                .as_deref()
                .unwrap_or("<missing>");
            let reason = if expected {
                "导入桩不在声明入口的调用闭包中"
            } else {
                "导入桩也在未绑定阶段的调用闭包中"
            };
            return Err(ShaderModuleDiagnostic::at(
                consumer.source(),
                filename,
                offset,
                ShaderModuleDiagnosticKind::Reflection,
                format!("{reason}：{} / {placeholder}", entry.name),
            ));
        }
    }
    Ok(())
}

fn reachable(
    module: &naga::Module,
    body: &naga::Block,
    replaced: &BTreeSet<naga::Handle<naga::Function>>,
) -> Vec<bool> {
    let mut seen = vec![false; module.functions.len()];
    let mut pending = vec![body];
    while let Some(body) = pending.pop() {
        control_flow::visit(body, |statement| {
            if let naga::Statement::Call { function, .. } = *statement
                && !std::mem::replace(&mut seen[function.index()], true)
                // 被替换的桩体不参与所选入口的依赖计算。
                && !replaced.contains(&function)
            {
                pending.push(&module.functions[function].body);
            }
        });
    }
    seen
}
