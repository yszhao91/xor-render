//! 原源、真实 Cook 与新作者副本合同；不以 JSON 节点数冒充几何尺寸保全。
use super::*;
use crate::importers::model_importer::tests::static_fixture as fixture;
use serde_json::json;

fn recipe(f: &fixture::Fixture, origin: ModelPrototypeOrigin) -> ModelPrototypeRecipe {
    let query = query_model_nodes(&f.path, f.root.path(), Default::default()).unwrap();
    ModelPrototypeRecipe {
        version: 1,
        scene_index: 0,
        node_index: 1,
        expected_source_sha256: query.source_proof.main.sha256,
        origin,
    }
}
fn cook(f: &fixture::Fixture, plan: &ModelPrototypePlan) -> ModelData {
    let path = f.root.path().join(&plan.destination_project_path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, &plan.gltf_json).unwrap();
    let output = ModelImporter::new()
        .import_with_source_proof(&path, &ImportOptions::default(), Some(f.root.path()))
        .unwrap();
    decode_model_payload(&output.data, Default::default()).unwrap()
}

#[test]
fn model_prototype_real_cook_preserves_mirror_size_slots_and_source_proof() {
    let f = fixture::Fixture::new();
    f.write();
    let original_cook = f.import(Default::default()).unwrap();
    let original_model = decode_model_payload(&original_cook.data, Default::default()).unwrap();
    let before = std::fs::read(&f.path).unwrap();
    let plan = plan_model_prototype(
        &f.path,
        f.root.path(),
        "Prototypes/selected.gltf",
        &recipe(&f, ModelPrototypeOrigin::NodeOrigin),
        Default::default(),
    )
    .unwrap();
    assert_eq!(std::fs::read(&f.path).unwrap(), before);
    assert!(
        !f.root.path().join("Prototypes").exists(),
        "计划不能写作者文件"
    );
    assert_eq!(plan.selected_source_nodes, [1]);
    assert_eq!(plan.selected_primitive_count, 2);
    assert_eq!(plan.source_proof.external.len(), 2);
    let document: serde_json::Value = serde_json::from_slice(&plan.gltf_json).unwrap();
    for table in [
        "meshes",
        "accessors",
        "materials",
        "bufferViews",
        "textures",
    ] {
        assert_eq!(
            document[table], f.json[table],
            "原始 {table} 索引与内容不改"
        );
    }
    assert_eq!(document["buffers"][0]["uri"], "../Models/mesh.bin");
    assert_eq!(document["images"][0]["uri"], "../Textures/shared.png");
    let cooked = cook(&f, &plan);
    assert_eq!(cooked.materials, original_model.materials);
    assert_eq!(cooked.images, original_model.images);
    assert_eq!(
        cooked.meshes[0].vertices.normals,
        original_model.meshes[0].vertices.normals
    );
    assert_eq!(cooked.meshes.len(), 2);
    assert_eq!(cooked.source_material_count, 2);
    assert_eq!(cooked.meshes[0].material_index, Some(1));
    assert_eq!(cooked.meshes[1].material_index, None);
    assert_eq!(
        cooked.meshes[0].vertices.positions,
        [[0.0, 0.0, 0.0], [-2.0, 0.0, 0.0], [0.0, 3.0, 0.0]]
    );
    assert_eq!(
        cooked.meshes[0].indices,
        [0, 2, 1],
        "原镜像的绕序仍由正式 Cook 修正"
    );
    assert_eq!(cooked.meshes[0].vertices.tangents[0][3], -1.0);
    crate::verify_imported_source_proof(
        f.root.path(),
        &f.path,
        &plan.source_proof,
        ModelImportLimits::default().max_source_bytes,
    )
    .unwrap();
    std::fs::write(f.root.path().join("Models/mesh.bin"), [0u8; 144]).unwrap();
    assert!(crate::verify_imported_source_proof(
        f.root.path(),
        &f.path,
        &plan.source_proof,
        ModelImportLimits::default().max_source_bytes
    )
    .is_err());
}

#[test]
fn model_prototype_complete_subtree_excludes_other_library_roots() {
    let mut f = fixture::Fixture::new();
    f.json["nodes"][1]["children"] = json!([2]);
    f.json["nodes"].as_array_mut().unwrap().extend([
        json!({"mesh":0,"translation":[1,0,0]}),
        json!({"mesh":0,"translation":[1000,0,0]}),
    ]);
    f.json["scenes"][0]["nodes"] = json!([0, 3]);
    f.write();
    let plan = plan_model_prototype(
        &f.path,
        f.root.path(),
        "Models/subtree.gltf",
        &recipe(&f, ModelPrototypeOrigin::NodeOrigin),
        Default::default(),
    )
    .unwrap();
    assert_eq!(plan.selected_source_nodes, [1, 2]);
    assert_eq!(plan.selected_primitive_count, 4);
    let model = cook(&f, &plan);
    assert_eq!(model.meshes.len(), 4);
    assert!(
        model
            .meshes
            .iter()
            .flat_map(|m| &m.vertices.positions)
            .all(|p| p[0].abs() < 5.0),
        "图库另一根节点不得进入原型"
    );
    assert_eq!(model.meshes[2].vertices.positions[0], [-2.0, 0.0, 0.0]);
}

#[test]
fn model_prototype_rejects_stale_source_animated_ancestors_missing_sources_and_budget() {
    let mut f = fixture::Fixture::new();
    f.write();
    let mut request = recipe(&f, ModelPrototypeOrigin::Preserve);
    request.expected_source_sha256[0] ^= 1;
    assert!(plan_model_prototype(
        &f.path,
        f.root.path(),
        "Models/result.gltf",
        &request,
        Default::default()
    )
    .is_err());
    request = recipe(&f, ModelPrototypeOrigin::Preserve);
    let zero = ModelImportLimits {
        max_working_bytes: 0,
        ..Default::default()
    };
    assert!(
        plan_model_prototype(&f.path, f.root.path(), "Models/result.gltf", &request, zero).is_err()
    );
    assert!(plan_model_prototype(
        &f.path,
        f.root.path(),
        "../escape.gltf",
        &request,
        Default::default()
    )
    .is_err());
    f.json["animations"] = json!([{"channels":[{"sampler":0,"target":{"node":0,"path":"translation"}}],
        "samplers":[{"input":4,"output":0}]}]);
    f.write();
    let request = recipe(&f, ModelPrototypeOrigin::Preserve);
    let error = plan_model_prototype(
        &f.path,
        f.root.path(),
        "Models/result.gltf",
        &request,
        Default::default(),
    )
    .unwrap_err();
    assert!(error.to_string().contains("动画"));
    f.json.as_object_mut().unwrap().remove("animations");
    f.write();
    std::fs::remove_file(f.root.path().join("Textures/shared.png")).unwrap();
    assert!(plan_model_prototype(
        &f.path,
        f.root.path(),
        "Models/result.gltf",
        &recipe(&f, ModelPrototypeOrigin::Preserve),
        Default::default()
    )
    .is_err());
}

#[test]
fn model_node_query_does_not_cook_or_require_external_files() {
    let f = fixture::Fixture::new();
    f.write();
    std::fs::remove_file(f.root.path().join("Models/mesh.bin")).unwrap();
    let query = query_model_nodes(&f.path, f.root.path(), Default::default()).unwrap();
    assert_eq!(query.nodes.len(), 2);
    assert_eq!(query.nodes[1].ancestor_indices, [0]);
    assert_eq!(query.nodes[1].material_indices, [Some(1), None]);
    assert_eq!(query.nodes[1].world_matrix[3], [2.0, 3.0, 0.0, 1.0]);
    assert!(query.source_proof.external.is_empty());
}

#[test]
fn model_prototype_does_not_claim_glb_or_node_less_library_support() {
    let mut f = fixture::Fixture::new();
    f.write();
    let request = recipe(&f, ModelPrototypeOrigin::Preserve);
    f.mesh_library();
    f.write();
    assert!(plan_model_prototype(
        &f.path,
        f.root.path(),
        "Models/output.gltf",
        &request,
        Default::default()
    )
    .is_err());
    let mut f = fixture::Fixture::new();
    f.glb();
    assert!(query_model_nodes(&f.path, f.root.path(), Default::default()).is_err());
}

#[test]
fn model_prototype_embedded_image_retains_original_uri_and_real_cook() {
    let mut f = fixture::Fixture::new();
    let data_uri = format!("data:image/png;base64,{}", fixture::base64(&f.png));
    f.json["images"][0]["uri"] = json!(data_uri);
    f.write();
    let plan = plan_model_prototype(
        &f.path,
        f.root.path(),
        "Models/data.gltf",
        &recipe(&f, ModelPrototypeOrigin::NodeOrigin),
        Default::default(),
    )
    .unwrap();
    let document: serde_json::Value = serde_json::from_slice(&plan.gltf_json).unwrap();
    assert_eq!(document["images"][0]["uri"], data_uri);
    assert_eq!(
        plan.source_proof.external.len(),
        1,
        "内嵌图片不得伪造外源文件证明"
    );
    let model = cook(&f, &plan);
    assert_eq!(
        model.images.len(),
        4,
        "MASK基础色新增真实覆盖用途，其余角色保留"
    );
    let material = &model.materials[0];
    assert_eq!(
        material.base_color_texture.unwrap().recipe,
        crate::TextureMipRecipe::Color {
            alpha: crate::TextureAlphaFilter::cutoff_coverage(1.25, 1.0).unwrap()
        }
    );
    assert_eq!(
        material.emissive_texture.unwrap().recipe,
        crate::TextureMipRecipe::Color {
            alpha: crate::TextureAlphaFilter::Independent
        }
    );
    assert_eq!(
        material.normal_texture.unwrap().recipe,
        crate::TextureMipRecipe::TangentNormal {
            source_y: crate::TextureNormalY::Positive
        }
    );
    assert_eq!(
        material.metallic_roughness_texture.unwrap().recipe,
        crate::TextureMipRecipe::LinearData
    );
    assert_eq!(
        material.occlusion_texture.unwrap().recipe,
        crate::TextureMipRecipe::LinearData
    );
}
