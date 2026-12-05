//! 真TerrainGrid→NoLOD批次装配及独立齐次角点oracle，不拿全Actor AABB伪作patch。
use super::*;
mod support;
use crate::canvas_wgpu::scene::mesh::{
    build_scene_with_assets, PrimitiveMeshes, SceneMeshAssetView,
};
use crate::canvas_wgpu::scene::view_params::columns;
use crate::{canvas_scene::*, production::*};
use rcmg_core::{Mat4, Quat};
use rcmg_game::{Vec3, Vec4};
use std::{collections::HashMap, sync::Arc};

pub(crate) fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let source = Arc::new(
        xor_asset::HeightfieldPayload::from_heights(
            65,
            65,
            vec![0.; 65 * 65].into(),
            Default::default(),
        )
        .unwrap(),
    );
    let (mesh, grid) = RenderTerrainGridAsset::from_heightfield(
        "patch-bound-terrain".into(),
        1,
        source,
        [400., 20., 400.],
        TerrainGridSettings {
            chunk_cells: 32,
            pixel_error: 2.,
        },
        1 << 28,
    )
    .unwrap();
    let mut object = CanvasSceneObject::new("one-terrain-owner", CanvasSceneShape::Cube);
    object.mesh_asset = Some(mesh.key.clone());
    (
        CanvasSceneSnapshot {
            objects: vec![object],
            ..Default::default()
        },
        RenderAssetSnapshot {
            meshes: vec![mesh],
            terrain_grids: vec![grid],
            ..Default::default()
        },
    )
}

#[test]
fn terrain_patch_clip_no_lod_has_canonical_bounds_and_distinct_light_views_keep_offcamera_casters()
{
    let (scene, assets) = input();
    let mesh = build_scene_with_assets(
        &scene,
        CanvasGizmoMode::Hidden,
        &PrimitiveMeshes::new(),
        SceneMeshAssetView {
            meshes: &HashMap::from([(assets.meshes[0].key.clone(), assets.meshes[0].clone())]),
            terrains: &HashMap::from([(
                assets.terrain_grids[0].mesh_key().into(),
                assets.terrain_grids[0].clone(),
            )]),
            controls: &HashMap::new(),
            lods: &HashMap::new(),
            max_buffer_size: 16 << 20,
            geometry_page_bytes: 16 << 20,
            geometry_prepare_limit_bytes: 1 << 28,
            lod_enabled: false,
            cancel: None,
            joint_cpu_limit: None,
        },
        &CompiledMaterialLibrary::default(),
        true,
    )
    .unwrap();
    assert!(mesh.lod.sources.is_empty());
    assert_eq!(
        mesh.batches
            .iter()
            .filter(|b| b.terrain_patch_bounds.is_some())
            .count(),
        4
    );
    let bounds = assets.terrain_grids[0].patches();
    let view = |i: usize| {
        let p = &bounds[i];
        let [x, y, z] = std::array::from_fn(|a| (p.minimum[a] + p.maximum[a]) * 0.5);
        let center = Vec3::new(x, y, z);
        columns(
            Mat4::orthographic_rh(-60., 60., -60., 60., 0.1, 300.)
                * Mat4::look_at_rh(center + Vec3::Y * 100., center, Vec3::Z),
        )
    };
    let a = view(0);
    let b = view(3);
    let keep = |v| {
        (0..mesh.batches.len())
            .filter(|&i| visible(&mesh, i, Some(v)))
            .collect::<Vec<_>>()
    };
    assert_eq!(keep(a), vec![0]);
    assert_eq!(keep(b), vec![3]);
    assert!(
        intersects(
            bounds[0].minimum,
            bounds[3].maximum,
            columns(Mat4::IDENTITY),
            a
        ),
        "整Actor相交不能替代patch门"
    );
    assert!(
        !keep(a).contains(&3) && keep(b).contains(&3),
        "光源独立：主视图外的patch仍能投影"
    );
    let grouped = crate::canvas_wgpu::scene::shadow_draw_routes::ShadowDrawRoutes::for_light(
        &mesh,
        false,
        Some(a),
    );
    assert_eq!(grouped.flat_map(|r| r.bins).collect::<Vec<_>>(), vec![0]);
}

#[test]
fn terrain_patch_clip_transformed_corners_negative_scale_and_boundary_match_independent_oracle() {
    let projection = Mat4::orthographic_rh(-4., 4., -3., 3., 0.1, 100.)
        * Mat4::look_at_rh(Vec3::new(0., 4., 8.), Vec3::ZERO, Vec3::Y);
    let minimum = [-1., -0.2, -2.];
    let maximum = [1., 0.3, 2.];
    for x in [-30., -1., 0., 1., 30.] {
        let model = Mat4::from_scale_rotation_translation(
            Vec3::new(-1.2, 0.7, 2.),
            Quat::from_rotation_y(0.6),
            Vec3::new(x, 0., 0.),
        );
        let clips: Vec<_> = (0..8)
            .map(|c| {
                let [x, y, z] = std::array::from_fn(|i| {
                    if c & (1 << i) == 0 {
                        minimum[i]
                    } else {
                        maximum[i]
                    }
                });
                projection * model * Vec4::new(x, y, z, 1.)
            })
            .collect();
        let outside = (0..6).any(|plane| {
            clips.iter().all(|p| match plane {
                0 => p.x < -p.w,
                1 => p.x > p.w,
                2 => p.y < -p.w,
                3 => p.y > p.w,
                4 => p.z < 0.,
                _ => p.z > p.w,
            })
        });
        assert_eq!(
            intersects(minimum, maximum, columns(model), columns(projection)),
            !outside
        );
    }
    assert!(intersects(
        [1., 0., 0.2],
        [1., 0., 0.2],
        columns(Mat4::IDENTITY),
        columns(Mat4::IDENTITY)
    ));
    assert!(
        intersects(
            [f32::NAN, 0., 0.],
            [1.; 3],
            columns(Mat4::IDENTITY),
            columns(Mat4::IDENTITY)
        ),
        "未知必须保守保留"
    );
}
