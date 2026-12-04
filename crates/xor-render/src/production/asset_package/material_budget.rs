//! 借用五槽名称预估继承成本，先拒绝循环/深度/冷放大，再复用原语义解析。
use super::{
    RenderAssetPackageError as Error, RenderAssetPackageLimits as Limits,
    RenderAssetPackageStats as Stats,
    error::{add, limit},
};
use crate::production::{
    CompiledMaterialLibrary, RenderAssetSnapshot, RenderMaterialAsset, RenderMaterialInstanceAsset,
    RenderMaterialTextures,
};
use std::collections::HashMap;
type Names<'a> = [Option<&'a str>; 15];
enum Node<'a> {
    Definition(&'a RenderMaterialAsset),
    Instance(&'a RenderMaterialInstanceAsset),
}
fn names(t: &RenderMaterialTextures) -> Names<'_> {
    t.texture_name_slots()
}

fn remember<'a>(
    states: &mut HashMap<&'a str, (Names<'a>, u32)>,
    key: &'a str,
    value: Names<'a>,
    depth: u32,
    total: &mut u64,
    limits: Limits,
) -> Result<(), Error> {
    for name in value.into_iter().flatten() {
        add(
            "解析后纹理名称字节",
            total,
            name.len() as u64,
            limits.max_resolved_texture_name_bytes,
        )?;
    }
    states.insert(key, (value, depth));
    Ok(())
}
pub(super) fn compile(
    assets: &RenderAssetSnapshot,
    limits: Limits,
    stats: &mut Stats,
) -> Result<CompiledMaterialLibrary, Error> {
    let total = assets
        .materials
        .len()
        .checked_add(assets.material_instances.len())
        .ok_or_else(|| Error::invalid("材质", "", "数量溢出"))?;
    limit("材质记录数", total as u64, limits.max_asset_records.into())?;
    let mut nodes = HashMap::new();
    nodes
        .try_reserve(total)
        .map_err(|_| Error::AllocationFailed)?;
    for material in &assets.materials {
        if nodes
            .insert(material.key.as_str(), Node::Definition(material))
            .is_some()
        {
            return Err(Error::invalid(
                "材质",
                &material.key,
                "定义与实例资源键必须共同唯一",
            ));
        }
    }
    for instance in &assets.material_instances {
        if nodes
            .insert(instance.key.as_str(), Node::Instance(instance))
            .is_some()
        {
            return Err(Error::invalid(
                "材质",
                &instance.key,
                "定义与实例资源键必须共同唯一",
            ));
        }
    }
    let mut states: HashMap<&str, (Names<'_>, u32)> = HashMap::new();
    states
        .try_reserve(total)
        .map_err(|_| Error::AllocationFailed)?;
    let mut resolved_bytes = 0;
    let mut raw_bytes = 0;
    for t in assets.materials.iter().map(|m| &m.textures).chain(
        assets
            .material_instances
            .iter()
            .map(|m| &m.overrides.textures),
    ) {
        for name in names(t).into_iter().flatten() {
            add(
                "原纹理名称字节",
                &mut raw_bytes,
                name.len() as u64,
                limits.max_total_string_bytes,
            )?;
        }
    }
    // 遍历顺序取作者Vec，而非HashMap；每个已解析节点仅收费一次。
    for key in assets
        .materials
        .iter()
        .map(|m| m.key.as_str())
        .chain(assets.material_instances.iter().map(|m| m.key.as_str()))
    {
        let mut cursor = key;
        let mut path: Vec<&str> = Vec::new();
        let mut resolved;
        let mut depth;
        loop {
            if let Some(value) = states.get(cursor) {
                resolved = value.0;
                depth = value.1;
                break;
            }
            if path.contains(&cursor) {
                return Err(Error::invalid("材质", cursor, "循环继承"));
            }
            match nodes.get(cursor) {
                Some(Node::Definition(material)) => {
                    resolved = names(&material.textures);
                    depth = 0;
                    remember(
                        &mut states,
                        cursor,
                        resolved,
                        depth,
                        &mut resolved_bytes,
                        limits,
                    )?;
                    break;
                }
                Some(Node::Instance(instance)) => {
                    limit(
                        "材质父链深度",
                        path.len() as u64 + 1,
                        limits.max_material_parent_depth.into(),
                    )?;
                    path.try_reserve(1).map_err(|_| Error::AllocationFailed)?;
                    path.push(cursor);
                    cursor = &instance.parent;
                }
                None => return Err(Error::invalid("材质", cursor, "父资源不存在")),
            }
        }
        for key in path.into_iter().rev() {
            depth = depth
                .checked_add(1)
                .ok_or_else(|| Error::invalid("材质", key, "父图深度溢出"))?;
            limit(
                "材质父链深度",
                depth.into(),
                limits.max_material_parent_depth.into(),
            )?;
            let Some(Node::Instance(instance)) = nodes.get(key) else {
                return Err(Error::invalid("材质", key, "父图状态错误"));
            };
            for (slot, value) in resolved.iter_mut().zip(names(&instance.overrides.textures)) {
                if value.is_some() {
                    *slot = value;
                }
            }
            remember(
                &mut states,
                key,
                resolved,
                depth,
                &mut resolved_bytes,
                limits,
            )?;
        }
    }
    stats.raw_texture_name_bytes = raw_bytes;
    stats.resolved_texture_name_bytes = resolved_bytes;
    let compiled = CompiledMaterialLibrary::compile(assets);
    if let Some(issue) = compiled.issues().first() {
        return Err(Error::invalid("材质", &issue.key, &issue.message));
    }
    let mut allocations = std::collections::HashSet::new();
    for (_, material) in compiled.iter() {
        if material
            .named_parameters
            .allocation_key()
            .is_some_and(|key| allocations.insert(key))
        {
            add(
                "解析命名材质值",
                &mut stats.decoded_unique_payload_bytes,
                material.named_parameters.logical_bytes() as u64,
                limits.max_decoded_payload_bytes,
            )?;
        }
    }
    Ok(compiled)
}
