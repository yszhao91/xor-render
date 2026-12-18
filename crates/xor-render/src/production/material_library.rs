//! 材质实例继承解析和错误隔离。

use std::collections::{HashMap, HashSet};
#[path = "material_library/inheritance.rs"]
mod inheritance;
use inheritance::apply_overrides;

use super::{
    RenderAssetSnapshot, RenderMaterialAsset, RenderMaterialInstanceAsset, ResolvedRenderMaterial,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialLibraryIssue {
    pub key: String,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct CompiledMaterialLibrary {
    materials: HashMap<String, ResolvedRenderMaterial>,
    issues: Vec<MaterialLibraryIssue>,
}

impl CompiledMaterialLibrary {
    /// 冷来源目录的clone收费；共享已编译图Arc不重复算源载荷。
    #[cfg(feature = "wgpu-backend")]
    pub(crate) fn cold_directory_capacity_bytes(&self) -> u64 {
        let mut bytes = self.materials.capacity() as u64
            * (std::mem::size_of::<(String, ResolvedRenderMaterial)>() as u64 + 16)
            + self.issues.capacity() as u64 * std::mem::size_of::<MaterialLibraryIssue>() as u64;
        let mut named_allocations = HashSet::new();
        for (key, m) in &self.materials {
            if m.named_parameters
                .allocation_key()
                .is_some_and(|key| named_allocations.insert(key))
            {
                bytes = bytes.saturating_add(m.named_parameters.logical_bytes() as u64);
            }
            bytes = bytes
                .saturating_add((key.capacity() + m.key.capacity() + m.label.capacity()) as u64);
            for key in m.textures.texture_keys() {
                bytes = bytes.saturating_add(key.len() as u64);
            }
        }
        for issue in &self.issues {
            bytes = bytes.saturating_add((issue.key.capacity() + issue.message.capacity()) as u64);
        }
        bytes
    }

    pub fn compile(snapshot: &RenderAssetSnapshot) -> Self {
        let definitions = unique_assets(&snapshot.materials);
        let instances = unique_instances(&snapshot.material_instances);
        let mut output = Self::default();
        report_duplicates(&snapshot.materials, &mut output.issues);
        report_instance_duplicates(&snapshot.material_instances, &mut output.issues);
        let keys = definitions
            .iter()
            .filter(|(_, a)| a.domain() == xor_asset::MaterialDomain::Surface)
            .map(|(key, _)| key)
            .chain(instances.keys())
            .cloned()
            .collect::<Vec<_>>();
        for key in keys {
            let mut visiting = HashSet::new();
            if let Err(message) = resolve(
                &key,
                &definitions,
                &instances,
                &mut output.materials,
                &mut visiting,
            ) {
                output.issues.push(MaterialLibraryIssue { key, message });
            }
        }
        output
    }

    pub fn get(&self, key: &str) -> Option<&ResolvedRenderMaterial> {
        self.materials.get(key)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &ResolvedRenderMaterial)> {
        self.materials.iter()
    }

    pub fn len(&self) -> usize {
        self.materials.len()
    }

    pub fn is_empty(&self) -> bool {
        self.materials.is_empty()
    }

    pub fn issues(&self) -> &[MaterialLibraryIssue] {
        &self.issues
    }
}

fn unique_assets(assets: &[RenderMaterialAsset]) -> HashMap<String, &RenderMaterialAsset> {
    assets
        .iter()
        .map(|asset| (asset.key.clone(), asset))
        .collect()
}

fn unique_instances(
    assets: &[RenderMaterialInstanceAsset],
) -> HashMap<String, &RenderMaterialInstanceAsset> {
    assets
        .iter()
        .map(|asset| (asset.key.clone(), asset))
        .collect()
}

fn resolve(
    key: &str,
    definitions: &HashMap<String, &RenderMaterialAsset>,
    instances: &HashMap<String, &RenderMaterialInstanceAsset>,
    resolved: &mut HashMap<String, ResolvedRenderMaterial>,
    visiting: &mut HashSet<String>,
) -> Result<ResolvedRenderMaterial, String> {
    if let Some(material) = resolved.get(key) {
        return Ok(material.clone());
    }
    if !visiting.insert(key.to_string()) {
        return Err(format!("材质实例形成循环继承：{key}"));
    }
    let material = if let Some(asset) = definitions.get(key) {
        asset.validate().map_err(|error| error.to_string())?;
        if asset.domain() != xor_asset::MaterialDomain::Surface {
            return Err("Surface材质/实例不能引用PostProcess域".into());
        }
        ResolvedRenderMaterial {
            thin_diffuse_from_alpha: false,
            key: asset.key.clone(),
            revision: asset.revision,
            label: asset.label.clone(),
            surface: asset.surface.clone(),
            textures: asset.textures.clone(),
            program: asset.surface_program().cloned(),
            named_parameters: super::material::named::resolve(
                asset.surface_program().map(|p| p.as_ref()),
                None,
                &asset.named_parameters,
            )?,
        }
    } else if let Some(instance) = instances.get(key) {
        instance.validate().map_err(|error| error.to_string())?;
        let mut parent = resolve(&instance.parent, definitions, instances, resolved, visiting)
            .map_err(|error| format!("父材质 {} 无法解析：{error}", instance.parent))?;
        apply_overrides(&mut parent, &instance.overrides)?;
        parent.key.clone_from(&instance.key);
        parent.label.clone_from(&instance.label);
        parent.revision = instance.revision;
        parent
            .surface
            .validate()
            .map_err(|error| error.to_string())?;
        parent
            .surface
            .validate_clearcoat(&parent.textures)
            .and_then(|_| parent.surface.validate_specular(&parent.textures))
            .and_then(|_| parent.surface.validate_glass(&parent.textures))
            .map_err(|error| error.to_string())?;
        parent
    } else {
        return Err("材质或材质实例不存在".to_string());
    };
    visiting.remove(key);
    resolved.insert(key.to_string(), material.clone());
    Ok(material)
}

fn report_duplicates(assets: &[RenderMaterialAsset], issues: &mut Vec<MaterialLibraryIssue>) {
    let mut seen = HashSet::new();
    for asset in assets {
        if !seen.insert(&asset.key) {
            issues.push(MaterialLibraryIssue {
                key: asset.key.clone(),
                message: "存在重复材质资源键，后项覆盖前项".to_string(),
            });
        }
    }
}

fn report_instance_duplicates(
    assets: &[RenderMaterialInstanceAsset],
    issues: &mut Vec<MaterialLibraryIssue>,
) {
    let mut seen = HashSet::new();
    for asset in assets {
        if !seen.insert(&asset.key) {
            issues.push(MaterialLibraryIssue {
                key: asset.key.clone(),
                message: "存在重复材质实例资源键，后项覆盖前项".to_string(),
            });
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "material_library/named_tests.rs"]
mod named_tests;
