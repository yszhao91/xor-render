//! 原 IR linker 完成绑定。共同阶段 writer 和布局守卫限定可交付的文本消费者。
use super::*;
use crate::shader_module::{layout, link, naga_core, specialization::emission};
use std::collections::BTreeSet;

type Diagnostic = ShaderModuleDiagnostic;
type Kind = ShaderModuleDiagnosticKind;

pub(super) fn link(
    source: &str,
    filename: &str,
    libraries: &[ShaderLibraryBindings<'_>],
    options: &ShaderModuleOptions,
    declared_entry: Option<(&str, ShaderLibraryEntryStage)>,
) -> Result<Arc<CompiledShaderModule>, Diagnostic> {
    let fail = |kind, message: String| Diagnostic::at(source, filename, 0, kind, message);
    let [first, extra @ ..] = libraries else {
        return Err(fail(Kind::Reflection, "至少选择一个Library".into()));
    };
    if libraries
        .iter()
        .any(|group| options.target != group.library.module.target())
    {
        return Err(fail(Kind::Target, "Library与消费者的目标能力不同".into()));
    }
    if !extra.is_empty() {
        let maximum = options
            .limits
            .max_source_bytes
            .min(super::super::limits::MAX_SOURCE_BYTES);
        libraries.iter().try_fold(source.len(), |total, group| {
            total
                .checked_add(group.library.source().len())
                .filter(|bytes| *bytes <= maximum)
                .ok_or_else(|| fail(Kind::Budget, "Library与消费者的联合源码超额".into()))
        })?;
    }
    let consumer = compile::compile_owned(source, filename, options)?;
    let endpoints = scope::entries(&consumer, filename, declared_entry)?;
    let bindings = bindings(&consumer, filename, libraries)?;
    if let Some((name, _)) = declared_entry {
        scope::check_reachable_bindings(&consumer, filename, name, &bindings)?;
    }
    let extra = extra
        .iter()
        .map(|group| link::AdditionalSource {
            module: &group.library.module._module,
            source: source_map(group.library),
        })
        .collect::<Vec<_>>();
    let (linked, consumer_offset) = link::link_with_sources(
        link::LinkRequest {
            left: &first.library.module._module,
            right: &consumer._module,
            sources: [
                source_map(first.library),
                link::SourceMap {
                    text: source,
                    label: filename,
                    span_bytes: source.len(),
                },
            ],
            roots: &[],
            bindings: &bindings,
            shared_types: &[],
            target: options.target,
            limits: options.limits,
        },
        &extra,
    )?;
    scope::check_endpoints(&linked, &endpoints)
        .map_err(|reason| fail(Kind::Stage, reason.into()))?;
    // 原属性记录按链接后的Span重新投影；首版库没有作者结构，只需消费者记录。
    let mut metadata = layout::capture(
        Arc::clone(&consumer.source),
        &consumer._module,
        options.target.capabilities(),
        &options.limits,
    )
    .map_err(|error| error.diagnostic(source, filename))?;
    metadata
        .shift_ir_spans(consumer_offset)
        .map_err(|error| error.diagnostic(source, filename))?;
    let original_layout = layout::project(&linked, &metadata, layout::LayoutPhase::Author)
        .map_err(|error| error.diagnostic(source, filename))?;
    let info = naga_core::validate(&linked, options.target.capabilities())
        .map_err(|error| fail(Kind::Validation, error.to_string()))?;
    let names = endpoints.iter().map(|entry| entry.name).collect::<Vec<_>>();
    let output = emission::emit_entries(&linked, &info, &names, options.target)
        .map_err(|error| fail(Kind::Unsupported, error))?;
    let program = compile::compile_owned(&output, "<linked-shader-library.wgsl>", options)?;
    scope::check_endpoints(&program._module, &endpoints)
        .map_err(|reason| fail(Kind::Unsupported, reason.into()))?;
    let exported_layout = layout::project(
        &program._module,
        &program.layout,
        layout::LayoutPhase::Author,
    )
    .map_err(|error| error.diagnostic(&output, "<linked-shader-library.wgsl>"))?;
    super::super::check_export_layout(&linked, &program._module, |a, b| {
        layout::check_type(&linked, &original_layout, a, &exported_layout, b)
    })
    .map_err(|error| fail(Kind::Unsupported, error))?;
    Ok(Arc::new(program))
}

fn source_map(library: &CompiledShaderLibrary) -> link::SourceMap<'_> {
    link::SourceMap {
        text: library.source(),
        label: library.filename(),
        span_bytes: library.source().len(),
    }
}

fn bindings(
    consumer: &CompiledShaderModule,
    filename: &str,
    libraries: &[ShaderLibraryBindings<'_>],
) -> Result<Vec<link::FunctionBind>, Diagnostic> {
    let fail = |offset, message| {
        Diagnostic::at(
            consumer.source(),
            filename,
            offset,
            Kind::Reflection,
            message,
        )
    };
    let maximum = super::super::limits::MAX_ENTRY_POINTS;
    libraries.iter().try_fold(0usize, |total, group| {
        total
            .checked_add(group.imports.len())
            .filter(|count| !group.imports.is_empty() && *count <= maximum)
            .ok_or_else(|| {
                fail(
                    0,
                    "消费者须指定1至64个显式Library绑定，且每库至少有一个绑定".into(),
                )
            })
    })?;
    let directory = consumer
        ._module
        .functions
        .iter()
        .filter_map(|(handle, function)| function.name.as_deref().map(|name| (name, handle)))
        .collect::<BTreeMap<_, _>>();
    let mut touched = BTreeSet::new();
    let mut result = Vec::new();
    for (index, group) in libraries.iter().enumerate() {
        for import in group.imports {
            let handle = *directory
                .get(import.placeholder)
                .ok_or_else(|| fail(0, format!("不存在消费者导入桩：{}", import.placeholder)))?;
            let offset = consumer
                ._module
                .functions
                .get_span(handle)
                .to_range()
                .map_or(0, |span| span.start);
            if !touched.insert(handle) {
                return Err(fail(offset, "消费者导入桩重复".into()));
            }
            let implementation = *group.library.handles.get(import.export).ok_or_else(|| {
                fail(
                    offset,
                    format!(
                        "Library {} 未显式导出：{}",
                        group.library.filename(),
                        import.export
                    ),
                )
            })?;
            result.push(link::FunctionBind {
                import: link::FunctionRef {
                    side: link::Side::Right,
                    handle,
                },
                implementation: link::FunctionRef {
                    side: link::Side::author(index),
                    handle: implementation,
                },
            });
        }
    }
    Ok(result)
}
