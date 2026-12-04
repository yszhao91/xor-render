//! 同一映射供原生应用和GPU入口使用，避免丢失Cook派生属性。
use super::*;
use xor_asset::importers::model_importer::{ModelImportSettings, ModelImporter};

fn source(name: &str) -> ModelData {
    ModelImporter::new()
        .load_model(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
                "../xor-asset/tests/fixtures/render-frames/{name}.gltf"
            )),
            &ModelImportSettings::default(),
        )
        .unwrap()
}

#[test]
fn real_cook_maps_complete_corner_attributes_and_multiple_primitives() {
    let mut model = source("flat-hard-edges");
    model.meshes.extend(source("mirrored-uv").meshes);
    model.meshes[1].material_index = Some(3);
    model.source_material_count = 4;
    let mut material = model.materials[0].clone();
    material.source_index = Some(3);
    model.materials.push(material);
    let asset = mesh_from_model("fixture".into(), 17, &model).unwrap();
    assert_eq!(asset.revision, 17);
    assert_eq!(asset.vertices.len(), 12);
    assert_eq!(asset.indices, (0..12).collect::<Vec<_>>().into());
    assert_eq!(asset.submeshes[1].index_start, 6);
    assert_eq!(asset.submeshes[1].material_slot, 3);
    assert_eq!(asset.submeshes[0].material_slot, 4);
    assert_eq!(
        asset.submeshes[0].default_material.as_deref(),
        Some("fixture#material:default")
    );
    assert_eq!(
        asset.submeshes[1].default_material.as_deref(),
        Some("fixture#material:3")
    );
    for (mesh, output) in model.meshes.iter().zip(asset.vertices.chunks(6)) {
        for (index, vertex) in output.iter().enumerate() {
            assert_eq!(vertex.position, mesh.vertices.positions[index]);
            assert_eq!(vertex.normal, mesh.vertices.normals[index]);
            assert_eq!(vertex.tangent, mesh.vertices.tangents[index]);
            assert_eq!(vertex.uv, mesh.vertices.uvs[index]);
        }
    }
    eprintln!("两基元：源8顶点→派生12顶点，48B属性576B，12索引48B；GPU颜色扩展另计");
}

#[test]
fn default_material_keeps_original_source_count_and_rejects_out_of_range() {
    let mut model = source("flat-hard-edges");
    let asset = mesh_from_model("default-fixture".into(), 1, &model).unwrap();
    assert_eq!(
        asset.submeshes[0].material_slot,
        model.source_material_count
    );
    assert_eq!(
        asset.submeshes[0].default_material.as_deref(),
        Some("default-fixture#material:default")
    );
    model.meshes[0].material_index = Some(model.source_material_count as usize);
    assert!(mesh_from_model("default-fixture".into(), 1, &model).is_err());
}

#[test]
fn sparse_source_material_ids_preserve_uv1_tangent_basis_and_reject_missing_stream() {
    let mut model = source("flat-hard-edges");
    model.source_material_count = 3;
    model.meshes[0].material_index = Some(2);
    let mut material = model.materials[0].clone();
    material.source_index = Some(2);
    material.normal_texture = Some(
        xor_asset::importers::model_importer::ModelTextureReference {
            image: 0,
            recipe: xor_asset::TextureMipRecipe::TangentNormal {
                source_y: xor_asset::TextureNormalY::Positive,
            },
            sampler: Default::default(),
            uv_transform: xor_asset::TextureUvTransform {
                tex_coord: 1,
                ..Default::default()
            },
        },
    );
    model.materials = vec![material];
    model.meshes[0].vertices.uv1 = model.meshes[0].vertices.uvs.clone();
    let mapped = mesh_from_model("sparse".into(), 1, &model).unwrap();
    assert_eq!(mapped.submeshes[0].tangent_tex_coord, 1);
    assert!(mapped.submeshes[0].uv1_available);
    assert_eq!(
        mapped.uv1.as_ref().unwrap().as_ref(),
        model.meshes[0].vertices.uv1.as_slice()
    );
    // 独立coat-only UV1切线必须保持Cook实际basis，不能误标成UV0。
    let coat_normal = model.materials[0].normal_texture.take().unwrap();
    model.materials[0].clearcoat = Some(xor_asset::importers::model_importer::ModelClearcoatData {
        parameters: Default::default(),
        factor_texture: None,
        roughness_texture: None,
        normal_texture: Some(coat_normal),
    });
    let coated = mesh_from_model("coat-only".into(), 1, &model).unwrap();
    assert_eq!(coated.submeshes[0].tangent_tex_coord, 1);
    assert!(coated.submeshes[0].uv1_available);
    assert_eq!(coated.vertices, mapped.vertices);
    // 基础normal恢复后优先选其basis；coat仍保留独立UV1。
    model.materials[0].normal_texture = Some(
        xor_asset::importers::model_importer::ModelTextureReference {
            uv_transform: Default::default(),
            ..coat_normal
        },
    );
    let base = mesh_from_model("base-first".into(), 1, &model).unwrap();
    assert_eq!(base.submeshes[0].tangent_tex_coord, 0);
    model.materials.clear();
    assert!(mesh_from_model("missing".into(), 1, &model).is_err());
}

#[test]
fn malformed_payload_does_not_publish_partial_geometry_or_constant_frames() {
    for fault in 0..7 {
        let mut model = source("flat-hard-edges");
        model.meshes.push(model.meshes[0].clone());
        match fault {
            0 => {
                model.meshes[1].vertices.normals.pop();
            }
            1 => model.meshes[1].vertices.tangents.clear(),
            2 => {
                model.meshes[1].vertices.uvs.pop();
            }
            3 => model.meshes[0].indices[0] = 6, // 不能借用后一基元的有效全局顶点。
            4 => model.meshes[1].vertices.positions[0][0] = f32::NAN,
            5 => model.meshes[1].vertices.normals[0] = [0.0; 3],
            _ => model.meshes[1].vertices.tangents[0] = [0.0, 0.0, 0.0, 1.0],
        }
        assert!(mesh_from_model("fixture".into(), 1, &model).is_err());
    }
}
