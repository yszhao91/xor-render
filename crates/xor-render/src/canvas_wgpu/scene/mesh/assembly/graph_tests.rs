//! 真继承/内联装配/Attrs与Storage槽身份；不复制Shader执行器。
use super::*;
use crate::production::{
    material_from_payload, ImportedRenderMaterial, RenderAssetSnapshot,
    RenderMaterialInstanceAsset, RenderMaterialOverrides,
};
use std::sync::Arc;
use xor_asset::{
    MaterialGraph, MaterialGraphNode, MaterialGraphOperation as Op, MaterialGraphOverride,
    MaterialGraphSurfaceOutput, MaterialGraphValue,
};

fn author(value: f32) -> Arc<MaterialGraph> {
    Arc::new(MaterialGraph::new(
        vec![MaterialGraphNode {
            id: 4,
            operation: Op::Constant {
                value: MaterialGraphValue::Scalar(value),
            },
        }],
        MaterialGraphSurfaceOutput {
            roughness: Some(4),
            ..Default::default()
        },
    ))
}

#[test]
fn e91_material_graph_inheritance_batch_identity_and_full_invalidation() {
    let source = author(0.2);
    let payload = xor_asset::MaterialPayload {
        schema: xor_asset::MATERIAL_SCHEMA_V12.into(),
        name: "父图".into(),
        graph: Some(MaterialGraphOverride::Graph(source.clone())),
        ..Default::default()
    };
    let ImportedRenderMaterial::Material(base) =
        material_from_payload("base", 1, &payload, str::to_string).unwrap()
    else {
        panic!()
    };
    let mut child = RenderMaterialInstanceAsset {
        key: "child".into(),
        revision: 1,
        label: "继承".into(),
        parent: "base".into(),
        overrides: RenderMaterialOverrides::default(),
    };
    let library = CompiledMaterialLibrary::compile(&RenderAssetSnapshot {
        materials: vec![base.clone()],
        material_instances: vec![child.clone()],
        ..Default::default()
    });
    assert!(Arc::ptr_eq(
        library.get("child").unwrap().program.as_ref().unwrap(),
        base.surface_program().unwrap()
    ));
    child.overrides.program = Some(crate::production::MaterialProgramOverride::Disabled);
    let library = CompiledMaterialLibrary::compile(&RenderAssetSnapshot {
        materials: vec![base],
        material_instances: vec![child],
        ..Default::default()
    });
    assert!(library.get("child").unwrap().program.is_none());
    assert!(library.get("base").unwrap().program.is_some());
    assert!(
        crate::production::material_from_payload_with_compiled_program(
            "mismatch",
            1,
            &payload,
            str::to_string,
            Some(xor_asset::CompiledMaterialProgram::from_graph(
                xor_asset::shared_material_graph_program(author(0.8)).unwrap()
            ))
        )
        .is_err()
    );

    let mut first = CanvasSceneObject::new("a", CanvasSceneShape::Cube);
    first.material.inline_graph = Some(MaterialGraphOverride::Graph(source));
    let mut second = first.clone();
    second.id = "b".into();
    second.material.inline_graph = Some(MaterialGraphOverride::Graph(author(0.8)));
    let mut scene = CanvasSceneSnapshot {
        objects: vec![first, second],
        ..Default::default()
    };
    for storage in [false, true] {
        let mesh = build_scene(
            &scene,
            CanvasGizmoMode::Hidden,
            &PrimitiveMeshes::new(),
            &HashMap::new(),
            &CompiledMaterialLibrary::default(),
            storage,
        );
        assert_eq!(
            mesh.material_parameters.len(),
            2,
            "数值相同而图不同必须保独立参数行"
        );
        assert_eq!(mesh.material_programs.len(), mesh.material_parameters.len());
        assert_eq!(mesh.batches.len(), 2, "两存储模式都不能误合不同图批次");
        assert_eq!(mesh.vertices.len(), 24, "改变材质图仍共享原几何");
        for (graph, batch) in mesh.material_programs.iter().zip(&mesh.batches) {
            assert!(Arc::ptr_eq(
                graph.as_ref().unwrap(),
                batch.material.program.as_ref().unwrap()
            ));
        }
        let mut instances = super::super::super::instances::PersistentInstances::default();
        instances.capture(&scene, &mesh, CanvasGizmoMode::Hidden);
        scene.objects[0].material.inline_graph = Some(MaterialGraphOverride::Disabled);
        assert!(
            instances.plan(&scene, CanvasGizmoMode::Hidden).is_none(),
            "图变化走原Full而不是纯参数Delta"
        );
        scene.objects[0].material.inline_graph = Some(MaterialGraphOverride::Graph(author(0.2)));
    }
    let uv1 = Arc::new(MaterialGraph::new(
        vec![
            MaterialGraphNode {
                id: 1,
                operation: Op::Uv { tex_coord: 1 },
            },
            MaterialGraphNode {
                id: 2,
                operation: Op::Swizzle {
                    input: 1,
                    components: vec![0],
                },
            },
        ],
        MaterialGraphSurfaceOutput {
            roughness: Some(2),
            ..Default::default()
        },
    ));
    scene.objects[0].material.inline_graph = Some(MaterialGraphOverride::Graph(uv1));
    let meshes = HashMap::new();
    let lods = HashMap::new();
    assert!(
        build_scene_with_assets(
            &scene,
            CanvasGizmoMode::Hidden,
            &PrimitiveMeshes::new(),
            SceneMeshAssetView {
                terrains: &std::collections::HashMap::new(),
                controls: &std::collections::HashMap::new(),
                meshes: &meshes,
                lods: &lods,
                max_buffer_size: u64::MAX,
                geometry_page_bytes: 16 << 20,
                geometry_prepare_limit_bytes: u64::MAX,
                lod_enabled: false,
                cancel: None,
                joint_cpu_limit: None,
            },
            &CompiledMaterialLibrary::default(),
            true
        )
        .is_err(),
        "实际图UV1需求不得借UV0 primitive伪准入"
    );
}
