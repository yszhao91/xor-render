//! 同一 Cook 修订和发布封套真实携全部库；作者删除后仍能检查。
use super::*;
use std::fs;

const MAIN: &str = "main.wgsl";
const A: &str = "library_a.wgsl";
const B: &str = "library_b.wgsl";
const CONSUMER: &str =
    include_str!("../../../../xor-xsl/src/shader_module/tests/multi_library/consumer.wgsl");
const LIBRARY_A: &str =
    include_str!("../../../../xor-xsl/src/shader_module/tests/multi_library/library_a.wgsl");
const LIBRARY_B: &str =
    include_str!("../../../../xor-xsl/src/shader_module/tests/multi_library/library_b.wgsl");

#[test]
fn multiple_libraries_share_one_cook_and_validate_every_published_source_row() {
    let temporary = tempfile::tempdir().unwrap();
    let root = temporary.path();
    for (name, source) in [(MAIN, CONSUMER), (A, LIBRARY_A), (B, LIBRARY_B)] {
        fs::write(root.join(name), source).unwrap();
    }
    let pipeline = ImportPipeline::new().with_metadata_root(root).unwrap();
    let id = AssetId::from_virtual_path;
    let request = ModuleCompileRequest {
        asset_id: id(MAIN),
        target: ShaderModuleTarget::baseline(),
        limits: Default::default(),
    };
    let group = |path, bindings: &[(&str, &str)]| ModuleLibrarySourceRecipe {
        library_asset_id: id(path),
        exports: bindings
            .iter()
            .map(|(_, export)| String::from(*export))
            .collect(),
        bindings: bindings
            .iter()
            .map(|(placeholder, export)| ModuleLibraryBinding {
                placeholder: String::from(*placeholder),
                export: String::from(*export),
            })
            .collect(),
    };
    let a = group(A, &[("import_a", "adjust"), ("import_extra", "extra")]);
    let b = group(B, &[("import_b", "adjust")]);
    let cook = |libraries| {
        pipeline.cook_shader_module_linked_libraries(
            &root.join(MAIN),
            &request,
            ModuleLibraryLinkRecipe {
                entry: "main".into(),
                stage: Default::default(),
                libraries,
            },
            vec![(id(B), root.join(B)), (id(A), root.join(A))],
        )
    };
    let first = cook(vec![b.clone(), a.clone()]).unwrap();
    let first_bytes = first.to_published_bytes().unwrap();
    assert_eq!(
        cook(vec![a.clone(), b.clone()])
            .unwrap()
            .to_published_bytes()
            .unwrap(),
        first_bytes
    );
    let report = first.report().linked_libraries().unwrap();
    let proof = first.report().source_proof();
    assert_eq!(report.libraries.len(), 2);
    for (row, source) in report.libraries.iter().zip(&proof.external) {
        assert_eq!(row.project_path, source.project_path);
        assert_eq!(row.library_asset_id, id(&source.project_path));
    }
    fs::write(root.join(B), LIBRARY_B.replace("2u", "3u")).unwrap();
    let next = cook(vec![a.clone(), b.clone()]).unwrap();
    assert_ne!(next.report().digest(), first.report().digest());
    assert_eq!(
        next.report().version().get(),
        first.report().version().get() + 1
    );
    fs::write(root.join(B), "fn undeclared()->u32 { return 0u; }").unwrap();
    assert!(cook(vec![a, b]).is_err());
    assert_eq!(
        pipeline.get_version(&request.asset_id),
        Some(next.report().version())
    );
    drop(pipeline);
    temporary.close().unwrap();

    let restored =
        CookedShaderModule::from_published_bytes(&first_bytes, Default::default()).unwrap();
    assert_eq!(restored.to_published_bytes().unwrap(), first_bytes);
    for tampered in [
        identity_change(&first_bytes, |row| {
            row["source_proof"]["external"]
                .as_array_mut()
                .unwrap()
                .reverse()
        }),
        identity_change(&first_bytes, |row| {
            row["linked_library"]["libraries"][0]["project_path"] =
                serde_json::json!("unrelated.wgsl");
        }),
        identity_change(&first_bytes, |row| {
            row["linked_library"]["libraries"][0]["library_asset_id"] =
                row["linked_library"]["libraries"][1]["library_asset_id"].clone();
        }),
    ] {
        assert!(CookedShaderModule::from_published_bytes(&tampered, Default::default()).is_err());
    }
}
