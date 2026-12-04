//! 首版函数库没有绑定或可变全局。导出签名和位置均取共同Core验证后的IR。
use super::*;
use naga::{Function, Handle, TypeInner};

type Handles = BTreeMap<String, Handle<Function>>;
type Diagnostic = ShaderModuleDiagnostic;
type Kind = ShaderModuleDiagnosticKind;

pub(super) fn exports(
    program: &CompiledShaderModule,
    filename: &str,
    requested: &[&str],
) -> Result<(Vec<ShaderLibraryExport>, Handles), Diagnostic> {
    let module = &program._module;
    let source = program.source();
    let fail = |offset, kind, message| Diagnostic::at(source, filename, offset, kind, message);
    if !module.entry_points.is_empty() {
        return Err(fail(0, Kind::Stage, "Library不能声明阶段入口"));
    }
    if requested.is_empty() || requested.len() > super::super::limits::MAX_ENTRY_POINTS {
        return Err(fail(
            0,
            Kind::Reflection,
            "Library须显式选择1至64个函数导出",
        ));
    }
    if !module.global_variables.is_empty()
        || !module.overrides.is_empty()
        || module.types.iter().any(|(handle, ty)| {
            matches!(ty.inner, TypeInner::Struct { .. })
                && !module
                    .special_types
                    .predeclared_types
                    .values()
                    .any(|t| *t == handle)
        })
    {
        return Err(fail(
            0,
            Kind::Unsupported,
            "首版纯函数Library不含全局变量、override或作者结构",
        ));
    }
    super::super::link::qualify(module)
        .map_err(|error| Diagnostic::at(source, filename, 0, error.kind, error.message))?;
    let directory = module
        .functions
        .iter()
        .filter_map(|(handle, function)| function.name.as_deref().map(|name| (name, handle)))
        .collect::<BTreeMap<_, _>>();
    let mut signatures = Vec::new();
    let mut handles = BTreeMap::new();
    for &name in requested {
        let handle = *directory.get(name).ok_or_else(|| {
            Diagnostic::at(
                source,
                filename,
                0,
                Kind::Reflection,
                format!("不存在Library导出函数：{name}"),
            )
        })?;
        let offset = module
            .functions
            .get_span(handle)
            .to_range()
            .map_or(0, |span| span.start);
        if handles.insert(name.to_string(), handle).is_some() {
            return Err(fail(offset, Kind::Reflection, "Library显式导出重复"));
        }
        let function = &module.functions[handle];
        let arguments = function
            .arguments
            .iter()
            .map(|argument| value_type(&module.types[argument.ty].inner))
            .collect::<Option<Vec<_>>>();
        let result = function
            .result
            .as_ref()
            .and_then(|result| value_type(&module.types[result.ty].inner));
        let (Some(arguments), Some(result)) = (arguments, result) else {
            return Err(fail(
                offset,
                Kind::Unsupported,
                "Library导出须接受标量/向量值并返回一个标量/向量值",
            ));
        };
        let (_, line, column) = super::super::source_position(source, offset);
        signatures.push(ShaderLibraryExport {
            name: name.into(),
            arguments,
            result,
            line,
            column,
        });
    }
    signatures.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    Ok((signatures, handles))
}

fn value_type(ty: &TypeInner) -> Option<ShaderLibraryValueType> {
    let (lanes, scalar) = match ty {
        TypeInner::Scalar(scalar) => (1, scalar),
        TypeInner::Vector { size, scalar } => (*size as u8, scalar),
        _ => return None,
    };
    Some(ShaderLibraryValueType {
        scalar: ShaderScalarType {
            kind: super::super::reflection::scalar_kind(scalar.kind),
            width: scalar.width,
        },
        lanes,
    })
}
