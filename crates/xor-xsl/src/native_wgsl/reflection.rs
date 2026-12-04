//! 有界IR结构反射；不推断任意控制流的终止或运行成本。
use super::*;

use crate::shader_module::ir::body_stats as statements;
pub(super) use crate::shader_module::ir::ir_items;

pub(super) fn reflect(
    module: &naga::Module,
    info: &naga::valid::ModuleInfo,
    material: naga::Handle<naga::Function>,
    ir_items: usize,
    interface: &crate::MaterialParameterInterface,
) -> NativeWgslReflection {
    let stages = info[material].available_stages;
    let input_usage = super::input_usage::usage(module, info, material);
    let imports = super::intrinsics::identify(module, material);
    let parameters = super::parameter_imports::identify(module, material, interface);
    let reachable = super::intrinsics::reachable(module, material);
    let texture_mask = imports
        .iter()
        .filter(|i| i.used_by_material)
        .fold(0u16, |mask, i| mask | (1 << i.slot.ordinal()));
    let default_uv_mask = imports
        .iter()
        .filter(|i| i.used_by_material && i.default_uv)
        .fold(0u16, |mask, i| mask | (1 << i.slot.ordinal()));
    NativeWgslReflection {
        uses_uv1: input_usage.uses_uv1,
        uses_time_seconds: input_usage.uses_time_seconds,
        named_parameter_mask: parameters
            .iter()
            .filter(|parameter| parameter.used_by_material)
            .fold(0, |mask, parameter| mask | (1u32 << parameter.slot)),
        texture_mask,
        default_uv_mask,
        stages: NativeWgslStages {
            vertex: texture_mask == 0 && stages.contains(naga::valid::ShaderStages::VERTEX),
            fragment: stages.contains(naga::valid::ShaderStages::FRAGMENT),
            compute: texture_mask == 0 && stages.contains(naga::valid::ShaderStages::COMPUTE),
        },
        resources: module
            .global_variables
            .iter()
            .map(|(h, global)| {
                let b = global.binding.as_ref().expect("资源合同已验证binding");
                NativeWgslResourceReflection {
                    name: global.name.clone().unwrap_or_default(),
                    binding: NativeWgslResourceBinding {
                        group: b.group,
                        binding: b.binding,
                        kind: match module.types[global.ty].inner {
                            naga::TypeInner::Image { .. } => NativeWgslResourceKind::Texture2dFloat,
                            _ => NativeWgslResourceKind::Sampler,
                        },
                    },
                    used_by_material: !info[material][h].is_empty(),
                }
            })
            .collect(),
        function_count: module.functions.len() - imports.len() - parameters.len(),
        ir_items,
        has_loops: module.functions.iter().any(|(_, f)| statements(&f.body).1),
        has_derivatives: reachable.iter().any(|handle| {
            module.functions[*handle].expressions.iter().any(|(_, e)| {
                matches!(
                    e,
                    naga::Expression::Derivative { .. }
                        | naga::Expression::ImageSample {
                            level: naga::SampleLevel::Auto | naga::SampleLevel::Bias(_),
                            ..
                        }
                )
            })
        }),
        static_sample_expressions: reachable
            .iter()
            .map(|handle| {
                module.functions[*handle]
                    .expressions
                    .iter()
                    .filter(|(_, e)| {
                        matches!(
                            e,
                            naga::Expression::ImageSample { .. }
                                | naga::Expression::ImageLoad { .. }
                        )
                    })
                    .count()
            })
            .sum::<usize>()
            + semantic_sample_expressions(module, &imports, &reachable),
    }
}

fn semantic_sample_expressions(
    module: &naga::Module,
    imports: &[super::intrinsics::Import],
    reachable: &std::collections::BTreeSet<naga::Handle<naga::Function>>,
) -> usize {
    let mut count = 0;
    for handle in reachable {
        let function = &module.functions[*handle];
        super::control_flow::visit(&function.body, |statement| {
            if let naga::Statement::Call { function, .. } = statement {
                count += usize::from(imports.iter().any(|i| {
                    i.function == *function
                        && !matches!(
                            i.operation,
                            NativeWgslTextureOperation::Size | NativeWgslTextureOperation::Levels
                        )
                }));
            }
        });
    }
    count
}
