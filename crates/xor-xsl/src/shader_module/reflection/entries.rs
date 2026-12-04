//! 每entry用Naga闭包分析中的global_uses，包含helper和来源传递，不取全模块并集。
use super::*;

pub(super) fn reflect(
    module: &naga::Module,
    info: &naga::valid::ModuleInfo,
    resources: &[naga::Handle<naga::GlobalVariable>],
    atomic: &[std::collections::BTreeSet<naga::Handle<naga::GlobalVariable>>],
    layouts: &crate::shader_module::layout::LayoutTable,
) -> Result<Vec<ShaderModuleEntryPoint>, String> {
    module
        .entry_points
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let sampling_pairs = super::sampling::reflect(info.get_entry_point(index), resources)?;
            let resources = resources
                .iter()
                .enumerate()
                .filter_map(|(resource_index, handle)| {
                    let usage = info.get_entry_point(index)[*handle];
                    (!usage.is_empty()).then_some(ShaderModuleResourceUse {
                        resource_index,
                        read: usage.contains(naga::valid::GlobalUse::READ),
                        write: usage.contains(naga::valid::GlobalUse::WRITE),
                        query: usage.contains(naga::valid::GlobalUse::QUERY),
                        atomic: usage.contains(naga::valid::GlobalUse::ATOMIC)
                            || atomic[index].contains(handle),
                    })
                })
                .collect();
            let (workgroup_storage_bytes, workgroup_storage_overridable) = layouts
                .entry_workgroup_usage(module, info, index)
                .map_err(|error| format!("{error:?}"))?;
            Ok(ShaderModuleEntryPoint {
                name: entry.name.clone(),
                stage: stage(entry.stage),
                workgroup_size: entry.workgroup_size,
                workgroup_size_overridable: entry
                    .workgroup_size_overrides
                    .map_or([false; 3], |axes| axes.map(|value| value.is_some())),
                workgroup_storage_overridable,
                workgroup_storage_bytes,
                resources,
                sampling_pairs,
            })
        })
        .collect()
}

fn stage(stage: naga::ShaderStage) -> ShaderModuleStage {
    match stage {
        naga::ShaderStage::Vertex => ShaderModuleStage::Vertex,
        naga::ShaderStage::Fragment => ShaderModuleStage::Fragment,
        naga::ShaderStage::Compute => ShaderModuleStage::Compute,
        naga::ShaderStage::Task => ShaderModuleStage::Task,
        naga::ShaderStage::Mesh => ShaderModuleStage::Mesh,
        naga::ShaderStage::RayGeneration => ShaderModuleStage::RayGeneration,
        naga::ShaderStage::Miss => ShaderModuleStage::Miss,
        naga::ShaderStage::AnyHit => ShaderModuleStage::AnyHit,
        naga::ShaderStage::ClosestHit => ShaderModuleStage::ClosestHit,
    }
}
