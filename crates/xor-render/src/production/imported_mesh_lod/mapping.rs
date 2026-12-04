use super::{
    ImportedModelLodBundle, ImportedModelLodDirectory, ImportedModelLodError as Error,
    ImportedModelLodSource, ModelLodBindingState as State, ModelLodBindingStatus,
};
use crate::production::{
    validate_lod_chain_identities, MeshLodAssetCatalog, RenderMeshLodChain, RenderMeshLodLevel,
    RenderMeshLodValidationError,
};
use std::collections::{HashMap, HashSet};
use xor_asset::{model_lod_directory::ModelLodDirectoryLimits, AssetId};

fn key(id: AssetId) -> String {
    format!("asset:{:016x}", id.as_u64())
}

/// 不 IO、不 GPU、不改传入资产；完整解析后才交应用层一次发布。
pub fn prepare_model_lods(
    sources: &[ImportedModelLodSource<'_>],
    directories: &[ImportedModelLodDirectory<'_>],
    previous: &[RenderMeshLodChain],
) -> Result<ImportedModelLodBundle, Error> {
    let mut by_id = HashMap::new();
    for source in sources {
        if source.mesh.key != key(source.asset_id) {
            return Err(Error::InvalidSourceKey);
        }
        if by_id.insert(source.asset_id, source).is_some() {
            return Err(Error::AmbiguousSource);
        }
    }
    let mut result = ImportedModelLodBundle {
        meshes: Vec::new(),
        chains: Vec::new(),
        statuses: Vec::new(),
    };
    let mut bases = HashSet::new();
    let mut directory_ids = HashSet::new();
    for input in directories {
        if !directory_ids.insert(input.asset_id) {
            return Err(Error::AmbiguousSource);
        }
        let directory = input.directory;
        directory
            .manifest
            .validate(ModelLodDirectoryLimits::default())
            .map_err(|error| Error::Directory(error.to_string()))?;
        if directory.level_assets.len() != directory.manifest.levels.len() {
            return Err(Error::InvalidDirectoryShape);
        }
        if let Some(id) = directory.base_asset {
            if !bases.insert(id) {
                return Err(Error::Render(
                    RenderMeshLodValidationError::DuplicateBaseChain,
                ));
            }
        }
        let references = std::iter::once((
            directory.base_asset,
            directory.manifest.base.import_revision,
        ))
        .chain(
            directory.level_assets.iter().copied().zip(
                directory
                    .manifest
                    .levels
                    .iter()
                    .map(|level| level.import_revision),
            ),
        );
        let mut resolved = Vec::new();
        let mut state = State::Bound;
        for (id, revision) in references {
            let Some(source) = id.and_then(|id| by_id.get(&id).copied()) else {
                state = State::MissingModel;
                break;
            };
            if !source.ready {
                state = State::ModelNotReady;
                break;
            }
            if source.mesh.revision != revision {
                state = State::StaleRevision;
                break;
            }
            resolved.push(source);
        }
        result.statuses.push(ModelLodBindingStatus {
            directory_id: input.asset_id,
            state,
        });
        if state != State::Bound {
            continue;
        }
        let base = resolved[0].mesh;
        let mut levels = Vec::new();
        for (ordinal, (source, level)) in resolved[1..]
            .iter()
            .zip(&directory.manifest.levels)
            .enumerate()
        {
            let mut mesh = source.mesh.clone();
            if mesh.submeshes.len() != base.submeshes.len()
                || mesh
                    .submeshes
                    .iter()
                    .zip(&base.submeshes)
                    .any(|(left, right)| left.material_slot != right.material_slot)
            {
                return Err(Error::Render(
                    RenderMeshLodValidationError::MaterialLayoutMismatch,
                ));
            }
            // base_slots是作者显式选择；只改私有别名，普通粗模默认材质仍保持原样。
            for (submesh, original) in mesh.submeshes.iter_mut().zip(&base.submeshes) {
                submesh
                    .default_material
                    .clone_from(&original.default_material);
            }
            mesh.key = format!(
                "author-lod:{:016x}:{ordinal}:{:016x}:{}",
                input.asset_id.as_u64(),
                source.asset_id.as_u64(),
                source.mesh.revision
            );
            mesh.revision = directory.manifest.revision;
            levels.push(RenderMeshLodLevel {
                mesh_key: mesh.key.clone(),
                revision: mesh.revision,
                geometric_error_local: level.geometric_error_local,
            });
            result.meshes.push(mesh);
        }
        result.chains.push(RenderMeshLodChain {
            base_mesh_key: base.key.clone(),
            base_revision: base.revision,
            revision: directory.manifest.revision,
            levels,
        });
    }
    validate_lod_chain_identities(previous, &result.chains).map_err(Error::Render)?;
    let mut all_meshes = sources
        .iter()
        .map(|source| source.mesh.clone())
        .collect::<Vec<_>>();
    all_meshes.extend(result.meshes.iter().cloned());
    let catalog = MeshLodAssetCatalog::new(&all_meshes, &result.chains).map_err(Error::Render)?;
    for chain in &result.chains {
        catalog
            .resolve(&chain.base_mesh_key)
            .map_err(Error::Render)?;
    }
    Ok(result)
}
