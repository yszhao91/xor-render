use super::*;

#[test]
fn mirrored_batches_share_geometry_and_preserve_source_edge_order() {
    let scene = CanvasSceneSnapshot {
        objects: (0..6)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                object.scale = if i % 2 == 0 {
                    [1.0; 3]
                } else {
                    [-1.0, 1.0, 1.0]
                };
                object.material.inline_surface.double_sided = i >= 4;
                object
            })
            .collect(),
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
        assert_eq!(mesh.batches.len(), 4);
        assert_eq!(mesh.vertices.len(), 24);
        for batch in &mesh.batches {
            for slot in batch.instances.clone() {
                assert_eq!(mesh.instances[slot as usize].mirrored(), batch.mirrored);
            }
        }
        let order = mesh
            .edge_batches
            .iter()
            .flat_map(|b| b.instances.clone())
            .map(|slot| mesh.instance_objects[slot as usize].as_deref().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            order,
            scene
                .objects
                .iter()
                .map(|o| o.id.as_str())
                .collect::<Vec<_>>()
        );
    }
}

fn build(scene: &CanvasSceneSnapshot) -> SceneMesh {
    build_scene(
        scene,
        CanvasGizmoMode::Hidden,
        &PrimitiveMeshes::new(),
        &HashMap::new(),
        &CompiledMaterialLibrary::default(),
        false,
    )
}

#[test]
fn repeated_objects_share_geometry_and_batch_instances() {
    let first = CanvasSceneObject::new("cube-a", CanvasSceneShape::Cube);
    let mut second = CanvasSceneObject::new("cube-b", CanvasSceneShape::Cube);
    second.position = [10.0, 0.0, 0.0];
    let single = build(&CanvasSceneSnapshot {
        objects: vec![first.clone()],
        ..Default::default()
    });
    let repeated = build(&CanvasSceneSnapshot {
        objects: vec![first, second],
        ..Default::default()
    });

    assert_eq!(repeated.vertices, single.vertices);
    assert_eq!(repeated.indices, single.indices);
    assert_eq!(repeated.instances.len(), 2);
    assert_eq!(repeated.batches.len(), 1);
    assert_eq!(repeated.triangle_count(), single.triangle_count() * 2);
}

#[test]
fn material_and_selection_changes_have_distinct_invalidation() {
    let mut scene = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("cube", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    let initial = build(&scene);
    scene.objects[0].material.inline_surface.roughness = 0.2;
    let material = build(&scene);
    assert_eq!(initial.vertices, material.vertices);
    assert_eq!(initial.indices, material.indices);
    assert_eq!(initial.instances, material.instances);

    scene.objects[0].selected = true;
    let selected = build(&scene);
    assert_eq!(material.vertices, selected.vertices);
    assert_eq!(material.indices, selected.indices);
    assert_ne!(material.instances, selected.instances);
}

#[test]
fn storage_groups_numeric_variants_but_preserves_resource_and_pipeline_boundaries() {
    let mut scene = CanvasSceneSnapshot {
        objects: (0..6)
            .map(|i| CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube))
            .collect(),
        ..Default::default()
    };
    for (i, object) in scene.objects.iter_mut().enumerate() {
        object.material.inline_surface.base_color = [i as f32 / 6.0, 0.2, 0.4, 1.0];
        object.material.inline_surface.roughness = 0.1 + i as f32 / 10.0;
        object.material.inline_surface.unlit = i == 1;
    }
    scene.objects[3].material.inline_textures.base_color = Some("other-texture".into());
    scene.objects[4].material.inline_surface.double_sided = true;
    scene.objects[5].cast_shadows = false;
    let storage = build_scene(
        &scene,
        CanvasGizmoMode::Hidden,
        &PrimitiveMeshes::new(),
        &HashMap::new(),
        &CompiledMaterialLibrary::default(),
        true,
    );
    let attributes = build(&scene);
    assert_eq!(storage.batches.len(), 4);
    assert_eq!(attributes.batches.len(), 6);
    assert_eq!(storage.batches[0].instances.len(), 3);
    assert_eq!(storage.material_parameters.len(), 6);
    assert_eq!(storage.vertices, attributes.vertices);
    assert_eq!(storage.indices, attributes.indices);
    assert_eq!(storage.triangle_count(), attributes.triangle_count());
    for mesh in [&storage, &attributes] {
        let ordered = mesh
            .edge_batches
            .iter()
            .flat_map(|edge| edge.instances.clone())
            .map(|draw| mesh.instance_objects[draw as usize].as_deref().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            ordered,
            scene
                .objects
                .iter()
                .map(|object| object.id.as_str())
                .collect::<Vec<_>>()
        );
    }
    for (draw, owner) in storage.instance_objects.iter().enumerate() {
        let object = scene
            .objects
            .iter()
            .find(|object| Some(&object.id) == owner.as_ref())
            .unwrap();
        let value = storage.material_parameters[storage.instance_materials[draw] as usize];
        assert_eq!(value.base_color, object.material.inline_surface.base_color);
        assert_eq!(
            value.flags[0],
            f32::from(object.material.inline_surface.unlit)
        );
    }
}
