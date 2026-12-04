use super::*;
use crate::ImportedSourceDependency;
use xor_xsl::shader_module::ShaderModuleOptions;

pub(super) fn capture(
    importer: &ShaderModuleImporter,
    path: &Path,
    root: Option<&Path>,
    retained: u64,
) -> XorResult<(Vec<u8>, ImportedSourceProof, CheckedModule)> {
    if importer
        .working_bytes()
        .checked_add(retained)
        .is_none_or(|n| n > 1 << 30)
    {
        return Err(wire::fail("源/编译/cache目录联合工作形状超额"));
    }
    if ShaderModuleLanguage::from_path(path)? != importer.language {
        return Err(wire::fail("作者路径语言不同"));
    }
    let absolute = path.canonicalize().map_err(wire::fail)?;
    let fallback = absolute
        .parent()
        .ok_or_else(|| wire::fail("作者源无父目录"))?;
    let root = root.unwrap_or(fallback);
    let max = wire::MAX_SOURCE_BYTES.min(importer.request.limits.max_source_bytes as u64);
    let (source, main) = ImportedSourceDependency::capture_utf8(root, path, max)?;
    let identities = crate::AssetIdentityStore::open(root)?;
    if identities.id_for(&main.project_path) != importer.request.asset_id {
        return Err(wire::fail("请求AssetId与项目作者路径的真实身份不同"));
    }
    let options = ShaderModuleOptions {
        target: importer.request.target,
        limits: importer.request.limits,
    };
    if let Some(input) = &importer.library {
        identities.verify_reference_path(importer.request.asset_id, &main.project_path)?;
        return super::library::capture(
            &source,
            main,
            root,
            &input.sources,
            &input.recipe,
            options,
            &identities,
        );
    }
    let (data, checked) = crate::shader_module_asset::source::compile_captured(
        &source,
        &main.project_path,
        importer.language,
        options,
    )?;
    Ok((
        data,
        ImportedSourceProof {
            main,
            external: Vec::new(),
        },
        checked,
    ))
}

pub(super) fn validate(
    importer: &ShaderModuleImporter,
    bytes: &[u8],
    filename: &str,
) -> XorResult<CheckedModule> {
    crate::shader_module_asset::validation::validate(
        bytes,
        importer.language,
        importer.request.target,
        importer.request.limits,
        filename,
    )
}

// 有项目的缓存命中只需同次捕获编译一次；与完整expected wire相等已证明全部派生字节。
pub(super) fn validate_profile<'a>(
    importer: &ShaderModuleImporter,
    bytes: &'a [u8],
) -> XorResult<wire::Artifact<'a>> {
    crate::shader_module_asset::validation::profile(
        bytes,
        importer.language,
        importer.request.target,
    )
}

#[cfg(test)]
mod tests {
    use crate::shader_module_asset::source::logical_working_bytes;
    use xor_xsl::shader_module::ShaderModuleLimits;
    #[test]
    fn policy_charge_tracks_tightened_real_core_limits_without_claiming_allocator_bytes() {
        let default = ShaderModuleLimits::default();
        let lower = ShaderModuleLimits {
            max_ir_items: default.max_ir_items - 1,
            ..default
        };
        assert_eq!(
            logical_working_bytes(default) - logical_working_bytes(lower),
            256
        );
        let upper = ShaderModuleLimits {
            max_ir_items: usize::MAX,
            max_source_bytes: usize::MAX,
            ..default
        };
        assert_eq!(logical_working_bytes(default), logical_working_bytes(upper));
        let zero = ShaderModuleLimits {
            max_ir_items: 0,
            max_source_bytes: 0,
            ..default
        };
        assert_eq!(logical_working_bytes(zero), 0);
    }
}
