use super::*;
use crate::canvas_scene::CanvasSceneShape;

#[test]
fn fitted_framing_contains_actual_builtin_vertices_in_wide_short_and_narrow_views() {
    for shape in [
        CanvasSceneShape::Cube,
        CanvasSceneShape::Sphere,
        CanvasSceneShape::Plane,
    ] {
        let vertices = match shape {
            CanvasSceneShape::Cube => crate::MeshBuilder::cube(2.).0,
            CanvasSceneShape::Sphere => crate::MeshBuilder::sphere(1., 24, 16).0,
            CanvasSceneShape::Plane => crate::MeshBuilder::plane(1.).0,
        };
        let mut object = CanvasSceneObject::new("focus", shape);
        object.position = [2., 3., 4.];
        object.scale = [-2., 3., 0.75];
        object.rotation_degrees = [17., 31., -24.];
        let transform = object_transform(&object);
        let scene = CanvasSceneSnapshot {
            objects: vec![object],
            ..Default::default()
        };
        for aspect in [850. / 200., 200. / 850., 1.] {
            for fov in [20., 48., 100.] {
                for ortho in [false, true] {
                    let mut camera = OrbitCamera::default();
                    let mut source = camera.scene_camera();
                    source.projection = if ortho {
                        crate::canvas_scene::CanvasProjection::Orthographic {
                            vertical_size: 2.,
                            near: 0.1,
                            far: 1000.,
                        }
                    } else {
                        crate::canvas_scene::CanvasProjection::Perspective {
                            vertical_fov_degrees: fov,
                            near: 0.1,
                            far: 1000.,
                        }
                    };
                    camera.apply_scene_camera(source);
                    assert!(focus_with_mask_fitted(
                        &mut camera,
                        &scene,
                        &RenderAssetSnapshot::default(),
                        Some(&["focus".into()]),
                        crate::canvas_scene::CanvasLayerMask::ALL,
                        aspect
                    ));
                    let vp = camera.view_projection(aspect);
                    for vertex in &vertices {
                        let world = transform_point(transform, vertex.position);
                        let clip = vp * rcmg_game::Vec4::new(world.x, world.y, world.z, 1.);
                        assert!(clip.w > 0.);
                        let p = clip.truncate() / clip.w;
                        assert!(
                            p.x.abs() <= 1. && p.y.abs() <= 1. && (0.0..=1.0).contains(&p.z),
                            "实际{shape:?}顶点被裁：aspect={aspect}, fov={fov}, ortho={ortho}, {p:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn framed_large_terrain_remains_inside_perspective_and_top_view_clip_planes() {
    use crate::production::{RenderTerrainGridAsset, TerrainGridSettings};
    use std::sync::Arc;
    let source = Arc::new(xor_asset::HeightfieldPayload::flat(65, 65, Default::default()).unwrap());
    let (mesh, pair) = RenderTerrainGridAsset::from_heightfield(
        "terrain:ground".into(),
        1,
        source,
        [100., 20., 100.],
        TerrainGridSettings::default(),
        16 << 20,
    )
    .unwrap();
    let mut object = CanvasSceneObject::new("ground", CanvasSceneShape::Plane);
    object.mesh_asset = Some(mesh.key.clone());
    let scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    let assets = RenderAssetSnapshot {
        meshes: vec![mesh],
        terrain_grids: vec![pair],
        ..Default::default()
    };
    for top in [false, true] {
        let mut camera = OrbitCamera::default();
        let mut initial = camera.scene_camera();
        if let crate::canvas_scene::CanvasProjection::Perspective { far, .. } =
            &mut initial.projection
        {
            *far = 50.;
        }
        camera.apply_scene_camera(initial);
        if top {
            camera.standard_view(crate::canvas_scene::CanvasStandardView::Top);
        }
        assert!(focus(
            &mut camera,
            &scene,
            &assets,
            Some(&["ground".into()])
        ));
        let vp = camera.view_projection(1.);
        for vertex in assets.meshes[0].vertices.iter() {
            let [x, y, z] = vertex.position;
            let clip = vp * rcmg_game::Vec4::new(x, y, z, 1.);
            assert!(clip.w > 0.);
            let ndc = clip.truncate() / clip.w;
            assert!(
                ndc.x.abs() <= 1. && ndc.y.abs() <= 1. && (0.0..=1.0).contains(&ndc.z),
                "构图后地形全部源顶点须在裁剪体内: {ndc:?}"
            );
        }
    }
}

#[test]
fn framing_transforms_local_proxy_geometry_to_world_space() {
    let mut object = CanvasSceneObject::new("face", CanvasSceneShape::Plane);
    object.renderable = false;
    object.position = [1000.0; 3];
    object.pick_triangles = vec![[[40.0, 10.0, 3.0], [60.0, 10.0, 3.0], [50.0, 30.0, 3.0]]].into();
    let bounds = object_world_bounds(
        &object,
        &RenderAssetSnapshot::default(),
        &mut MeshBounds::default(),
    )
    .unwrap();
    assert_eq!(
        bounds,
        (
            Vec3::new(1040.0, 1010.0, 1003.0),
            Vec3::new(1060.0, 1030.0, 1003.0)
        )
    );
}

#[test]
fn framing_unions_all_matching_objects_and_ignores_hidden_objects() {
    let mut first = CanvasSceneObject::new("part", CanvasSceneShape::Cube);
    first.position = [10.0, 0.0, 0.0];
    let mut second = first.clone();
    second.position[0] = 30.0;
    let mut hidden = first.clone();
    hidden.position[0] = 10000.0;
    hidden.visible = false;
    let scene = CanvasSceneSnapshot {
        objects: vec![first, second, hidden],
        ..Default::default()
    };
    let mut camera = OrbitCamera::default();
    assert!(focus(
        &mut camera,
        &scene,
        &RenderAssetSnapshot::default(),
        Some(&["part".into()])
    ));
    assert_eq!(camera.scene_camera().target, Some([20.0, 0.0, 0.0]));
    assert!(!focus(
        &mut camera,
        &scene,
        &RenderAssetSnapshot::default(),
        Some(&["missing".into()])
    ));
}
