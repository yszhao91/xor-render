//! 有界森林结构验证；只借成员名称，不递归栈、不复制整份作者对象。
use super::{error::invalid, types::*, CanvasHlodError as Error};
use std::collections::{HashMap, HashSet};

pub(crate) fn validate_groups(groups: &[CanvasHlodGroup]) -> Result<(), Error> {
    limit("组", groups.len(), MAX_GROUPS)?;
    let references = groups
        .iter()
        .try_fold(0usize, |count, group| {
            count
                .checked_add(group.fine_objects.len())?
                .checked_add(group.children.len())
        })
        .ok_or(Error::CapacityExceeded {
            resource: "成员算术",
            required: u64::MAX,
            limit: MAX_REFERENCES as u64,
        })?;
    limit("成员", references, MAX_REFERENCES)?;
    let mut ids = HashMap::new();
    ids.try_reserve(groups.len())
        .map_err(|_| Error::AllocationFailed("组索引"))?;
    let mut proxies = HashSet::new();
    proxies
        .try_reserve(groups.len())
        .map_err(|_| Error::AllocationFailed("代理索引"))?;
    let mut fine = HashSet::new();
    fine.try_reserve(references)
        .map_err(|_| Error::AllocationFailed("成员索引"))?;
    for (index, group) in groups.iter().enumerate() {
        if group.id.trim().is_empty() || group.proxy_object.trim().is_empty() {
            return Err(invalid(&group.id, "组与代理名称不能为空"));
        }
        if !group.switch_distance.is_finite() || group.switch_distance <= 0.0 {
            return Err(invalid(&group.id, "切换距离必须有限且严格正"));
        }
        if group
            .source_proof
            .is_some_and(|p| p.version != CanvasHlodSourceProof::VERSION)
        {
            return Err(invalid(&group.id, "来源证明算法版本未知"));
        }
        if ids.insert(group.id.as_str(), index).is_some() {
            return Err(invalid(&group.id, "组名称重复"));
        }
        if !proxies.insert(group.proxy_object.as_str()) {
            return Err(invalid(&group.id, "代理不能同时属于多个组"));
        }
        if group.fine_objects.is_empty() && group.children.is_empty() {
            return Err(invalid(&group.id, "组展开后必须有原件"));
        }
        for object in &group.fine_objects {
            if object.trim().is_empty() || !fine.insert(object.as_str()) {
                return Err(invalid(&group.id, "原件名称为空、重复或跨组重叠"));
            }
        }
    }
    if let Some(group) = groups
        .iter()
        .find(|g| fine.contains(g.proxy_object.as_str()))
    {
        return Err(invalid(&group.id, "代理不能充当任何组的原件"));
    }
    let mut parents = Vec::new();
    parents
        .try_reserve_exact(groups.len())
        .map_err(|_| Error::AllocationFailed("父索引"))?;
    parents.resize(groups.len(), None);
    for (parent, group) in groups.iter().enumerate() {
        for child in &group.children {
            let Some(&index) = ids.get(child.as_str()) else {
                return Err(invalid(&group.id, "子组不存在"));
            };
            if parents[index].replace(parent).is_some() {
                return Err(invalid(&group.id, "子组重复或有多个父组"));
            }
        }
    }
    // 每节点至多一父，最多检查32个祖先；环和超深均无法通过，不依赖可爆栈DFS。
    for (index, group) in groups.iter().enumerate() {
        let mut current = index;
        let mut depth = 1u8;
        while let Some(parent) = parents[current] {
            if parent == index || depth >= MAX_DEPTH {
                return Err(invalid(&group.id, "依赖有环或祖先深度超过32"));
            }
            current = parent;
            depth += 1;
        }
    }
    Ok(())
}

fn limit(resource: &'static str, required: usize, maximum: usize) -> Result<(), Error> {
    if required > maximum {
        return Err(Error::CapacityExceeded {
            resource,
            required: required as u64,
            limit: maximum as u64,
        });
    }
    Ok(())
}
