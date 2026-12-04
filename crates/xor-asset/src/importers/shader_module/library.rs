//! 同一次 Cook 读取并验证全部真实作者，联合调用唯一 WGSL 链接器。
use crate::shader_module_asset::{
    CheckedModule, LibraryPublication, ModuleLibraryLinkRecipe, wire,
};
use crate::{AssetId, AssetIdentityStore, ImportedSourceDependency, ImportedSourceProof};
use std::path::{Path, PathBuf};
use xor_base::XorResult;
use xor_xsl::shader_module::{
    ShaderLibraryBindings, ShaderLibraryImport, ShaderModuleOptions, compile_shader_library,
    link_shader_libraries_entry,
};

pub(super) fn capture(
    source: &str,
    main: ImportedSourceDependency,
    root: &Path,
    paths: &[(AssetId, PathBuf)],
    recipe: &ModuleLibraryLinkRecipe,
    options: ShaderModuleOptions,
    identities: &AssetIdentityStore,
) -> XorResult<(Vec<u8>, ImportedSourceProof, CheckedModule)> {
    let mut retained = main.bytes;
    let max_source = wire::MAX_SOURCE_BYTES.min(options.limits.max_source_bytes as u64);
    let mut remaining_ir = options
        .limits
        .max_ir_items
        .min(ShaderModuleOptions::default().limits.max_ir_items);
    let mut external = Vec::with_capacity(paths.len());
    let mut libraries = Vec::with_capacity(paths.len());
    for ((id, path), group) in paths.iter().zip(&recipe.libraries) {
        let remaining_source = max_source
            .checked_sub(retained)
            .filter(|bytes| *bytes != 0)
            .ok_or_else(|| wire::fail("链接Module和Library的联合作者源限额不足"))?;
        let (library_source, proof) =
            ImportedSourceDependency::capture_utf8(root, path, remaining_source)?;
        identities.verify_reference_path(*id, &proof.project_path)?;
        retained += proof.bytes;
        let exports = group.exports.iter().map(String::as_str).collect::<Vec<_>>();
        let mut limits = options.limits;
        limits.max_ir_items = remaining_ir;
        let restricted = ShaderModuleOptions {
            target: options.target,
            limits,
        };
        let library =
            compile_shader_library(&library_source, &proof.project_path, &exports, &restricted)
                .map_err(wire::fail)?;
        remaining_ir = remaining_ir
            .checked_sub(library.ir_items())
            .ok_or_else(|| wire::fail("链接前Library联合IR限额不足"))?;
        external.push(proof);
        libraries.push(library);
    }
    let imported = recipe
        .libraries
        .iter()
        .map(|group| {
            group
                .bindings
                .iter()
                .map(|binding| ShaderLibraryImport {
                    placeholder: &binding.placeholder,
                    export: &binding.export,
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let groups = libraries
        .iter()
        .zip(&imported)
        .map(|(library, imports)| ShaderLibraryBindings { library, imports })
        .collect::<Vec<_>>();
    let module = link_shader_libraries_entry(
        source,
        &main.project_path,
        &recipe.entry,
        recipe.stage,
        &groups,
        &options,
    )
    .map_err(wire::fail)?;
    let linked = LibraryPublication::capture(
        recipe,
        libraries
            .iter()
            .zip(&external)
            .map(|(code, proof)| (proof.project_path.as_str(), code.exports())),
    )?;
    let data = wire::encode(super::ShaderModuleLanguage::Wgsl, &module)?;
    let proof = ImportedSourceProof { main, external };
    Ok((
        data,
        proof,
        CheckedModule {
            digest: module.digest(),
            reflection: module.reflection().clone(),
            library: Some(linked),
        },
    ))
}
