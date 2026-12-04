//! 动态源与primitive权重bank同一冷资格；借用验证不复制大型顶点/键数组。
use super::*;
use std::collections::BTreeMap;
pub(super) fn row(data: &[u8], offset: &mut usize) -> ModelSkinVertex {
    let joints = core::array::from_fn(|_| {
        let v = u16::from_le_bytes(data[*offset..*offset + 2].try_into().expect("已预检48B行"));
        *offset += 2;
        v
    });
    let weights = core::array::from_fn(|_| {
        let v = f32::from_bits(u32::from_le_bytes(
            data[*offset..*offset + 4].try_into().expect("已预检48B行"),
        ));
        *offset += 4;
        v
    });
    ModelSkinVertex { joints, weights }
}
fn records(scene: &ModelDynamicScene) -> XorResult<u64> {
    let mut n = scene.nodes.len() as u64 + scene.skins.len() as u64 + scene.clips.len() as u64;
    for s in &scene.skins {
        n = checked_add(n, s.joints.len() as u64)?;
    }
    for c in &scene.clips {
        n = checked_add(n, c.samplers.len() as u64 + c.channels.len() as u64)?;
    }
    Ok(n)
}
pub(super) fn validate(model: &ModelData, limits: ModelImportLimits) -> XorResult<()> {
    if (model.source_kind == ModelSourceKind::DynamicScene) != model.dynamic_scene.is_some() {
        return Err(fail("动态源presence与source模式不一致"));
    }
    let Some(scene) = &model.dynamic_scene else {
        if model
            .meshes
            .iter()
            .any(|m| m.skin_binding.is_some() || !m.morph_targets.is_empty())
        {
            return Err(fail("skin缺动态源"));
        }
        return Ok(());
    };
    dynamic::validate(scene, limits)?;
    let base = model.meshes.len() as u64 + model.materials.len() as u64 + model.images.len() as u64;
    if checked_add(base, records(scene)?)? > u64::from(limits.max_records) {
        return Err(source::budget_error());
    }
    let nodes = scene
        .nodes
        .iter()
        .map(|n| (n.source_index, n))
        .collect::<BTreeMap<_, _>>();
    let materials = model
        .materials
        .iter()
        .map(|m| (m.source_index, m))
        .collect::<BTreeMap<_, _>>();
    for mesh in &model.meshes {
        if mesh.source.node.is_none_or(|n| !nodes.contains_key(&n)) {
            return Err(fail("mesh原node未在动态源目录"));
        }
        morph::typed(mesh, nodes[&mesh.source.node.expect("上面已查node")])?;
        if materials
            .get(&mesh.material_index.map(|i| i as u32))
            .is_some_and(|m| {
                m.volume
                    .as_ref()
                    .is_some_and(|v| v.parameters.thickness > 0.)
            })
        {
            return Err(fail("Unsupported: 动态Volume正厚度"));
        }
        if let Some(binding) = &mesh.skin_binding {
            let skin = scene
                .skins
                .get(binding.skin as usize)
                .ok_or_else(|| fail("skin目录越界"))?;
            if binding.joint_bounds.len() != skin.joints.len() {
                return Err(fail("joint bounds数量不符"));
            }
            let checked = dynamic::joint_bounds(
                &binding.vertices,
                &mesh.vertices.positions,
                skin.joints.len(),
            )?;
            if checked != binding.joint_bounds {
                return Err(fail("joint支持bounds与实际正权重顶点不符"));
            }
            for row in &binding.vertices {
                if (row.weights.iter().map(|v| f64::from(*v)).sum::<f64>() - 1.).abs() > 1e-5 {
                    return Err(fail("skin规范权重未归一"));
                }
            }
        }
    }
    Ok(())
}
pub(super) fn preflight(
    metadata: &schema::Metadata,
    data: &[u8],
    dynamic: Option<&dynamic::wire::DynamicReadPlan<'_>>,
) -> XorResult<()> {
    if (metadata.source_kind == ModelSourceKind::DynamicScene) != dynamic.is_some() {
        return Err(fail("动态bank/source模式不一致"));
    }
    let Some(plan) = dynamic else {
        if metadata
            .meshes
            .iter()
            .any(|m| m.skin_binding.is_some() || m.morph_targets.is_some())
        {
            return Err(fail("skin缺动态bank"));
        }
        return Ok(());
    };
    let nodes = plan
        .scene
        .nodes
        .iter()
        .map(|n| (n.source_index, n))
        .collect::<BTreeMap<_, _>>();
    let materials = metadata
        .materials
        .iter()
        .map(|m| (m.source_index, m))
        .collect::<BTreeMap<_, _>>();
    for mesh in &metadata.meshes {
        if mesh.source.node.is_none_or(|n| !nodes.contains_key(&n)) {
            return Err(fail("动态mesh node来源不在目录"));
        }
        morph::borrowed(mesh, data, nodes[&mesh.source.node.expect("上面已查node")])?;
        if materials.get(&mesh.material_index).is_some_and(|m| {
            m.volume
                .as_ref()
                .is_some_and(|v| f32::from_bits(v.factors[0]) > 0.)
        }) {
            return Err(fail("Unsupported: 动态Volume正厚度"));
        }
        let Some(binding) = &mesh.skin_binding else {
            continue;
        };
        let skin = plan
            .scene
            .skins
            .get(binding.skin as usize)
            .ok_or_else(|| fail("借用skin目录越界"))?;
        if binding.joint_bounds.len() != skin.joints.len() {
            return Err(fail("借用joint bounds数量不符"));
        }
        let raw = bytes_slice(data, mesh.bank)?;
        let base = if mesh.has_uv1 { 56 } else { 48 };
        let stride = base + 48;
        let bounds = dynamic::joint_bounds_rows(
            mesh.vertices as usize,
            |i| {
                let mut offset = i * stride + base;
                row(raw, &mut offset)
            },
            |i| {
                core::array::from_fn(|axis| {
                    let start = i * stride + axis * 4;
                    f32::from_bits(u32::from_le_bytes(
                        raw[start..start + 4].try_into().expect("完整位置"),
                    ))
                })
            },
            skin.joints.len(),
        )?;
        for (actual, expected) in bounds.iter().zip(&binding.joint_bounds) {
            let expected = expected.map(|v| ModelJointBounds {
                min: core::array::from_fn(|i| f32::from_bits(v[i])),
                max: core::array::from_fn(|i| f32::from_bits(v[i + 3])),
            });
            if *actual != expected {
                return Err(fail("借用joint bounds未覆盖实际支持顶点"));
            }
        }
    }
    Ok(())
}
