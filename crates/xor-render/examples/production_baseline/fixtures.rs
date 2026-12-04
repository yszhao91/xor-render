//! 固定种子、无 IO 的合成 ISM 场景；不能替代 LS 建筑/游戏的画质验收。

use super::arguments::{Arguments, ChangeCase};
use xor_render::{
    MeshBuilder,
    canvas_scene::{
        CanvasCameraCommand, CanvasInstanceDelta, CanvasInstanceUpdate, CanvasSceneObject,
        CanvasSceneShape, CanvasSceneSnapshot,
    },
    canvas_wgpu::WgpuCanvasRenderer,
    production::{RenderAssetSnapshot, RenderMeshAsset, RenderMeshVertex, RenderSubmesh},
};

pub(super) fn scene(
    count: usize,
    material_variants: usize,
    visible_percent: Option<usize>,
) -> CanvasSceneSnapshot {
    CanvasSceneSnapshot {
        objects: (0..count)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                object.position = [(i % 1000) as f32 * 3.0, 0.0, (i / 1000) as f32 * 3.0];
                if let Some(percent) = visible_percent {
                    // 默认相机可见中心的紧凑微型实例；其余位于远平面外。
                    object.scale = [0.002; 3];
                    object.position = if i % 100 < percent {
                        [
                            (i % 1000) as f32 * 0.004 - 2.0,
                            (i / 1000) as f32 * 0.004 - 2.0,
                            0.0,
                        ]
                    } else {
                        [10000.0 + (i % 1000) as f32 * 0.004, 0.0, 0.0]
                    };
                }
                object.cast_shadows = false;
                object.mesh_asset = Some("fixture-cube".into());
                if material_variants > 1 {
                    object.material.inline_surface.roughness =
                        0.04 + 0.9 * (i % material_variants) as f32 / material_variants as f32;
                }
                object
            })
            .collect(),
        ..Default::default()
    }
}

pub(super) fn assets() -> RenderAssetSnapshot {
    let (vertices, indices) = MeshBuilder::cube(2.0);
    let count = indices.len() as u32;
    RenderAssetSnapshot {
        meshes: vec![RenderMeshAsset {
            animation: None,
            uv1: None,
            key: "fixture-cube".into(),
            revision: 1,
            vertices: vertices
                .iter()
                .map(|v| RenderMeshVertex {
                    position: v.position,
                    normal: v.normal,
                    uv: v.uv,
                    tangent: v.tangent,
                })
                .collect::<Vec<_>>()
                .into(),
            indices: indices.into(),
            submeshes: vec![RenderSubmesh {
                primitive: Default::default(),
                volume_transform: None,
                uv1_available: false,
                tangent_tex_coord: 0,
                edge_indices: None,
                index_start: 0,
                index_count: count,
                material_slot: 0,
                default_material: None,
            }],
        }],
        ..Default::default()
    }
}

/// 按输入合同稀疏修改；宿主复制/选择/Delta 成本由 input_cpu_us 单独计量。
pub(super) fn change(
    args: &Arguments,
    frame: usize,
    scene: &mut CanvasSceneSnapshot,
    assets: &mut RenderAssetSnapshot,
    renderer: &mut WgpuCanvasRenderer,
) -> Result<(), String> {
    let case = args.case;
    let changed = (scene.objects.len() * args.update_percent).div_ceil(100);
    // 稳定帧、相机和资产更新没有实体 Delta，不能先生成 O(k) 索引污染输入计时。
    let changed_indices = (0..if matches!(
        case,
        ChangeCase::Stable | ChangeCase::Camera | ChangeCase::Asset
    ) {
        0
    } else {
        changed
    })
        .map(|i| {
            if args.spread_updates {
                i * scene.objects.len() / changed
            } else {
                i
            }
        })
        .collect::<Vec<_>>();
    let alternate = frame.is_multiple_of(2);
    match case {
        ChangeCase::Stable => return Ok(()),
        ChangeCase::Camera => {
            let mut camera = renderer.camera_state();
            camera.position[0] += 0.01;
            renderer.apply_camera_command(&CanvasCameraCommand::SetView(camera));
            return Ok(());
        }
        ChangeCase::Selection => {
            for &index in &changed_indices {
                let object = &mut scene.objects[index];
                object.selected = alternate;
            }
        }
        ChangeCase::Transform => {
            for &index in &changed_indices {
                let object = &mut scene.objects[index];
                object.position[1] = if alternate { 1.0 } else { 0.0 };
            }
        }
        ChangeCase::Material => {
            for &index in &changed_indices {
                let object = &mut scene.objects[index];
                object.material.inline_surface.roughness = if alternate { 0.2 } else { 0.8 };
            }
        }
        ChangeCase::Geometry => {
            for &index in &changed_indices {
                let object = &mut scene.objects[index];
                object.mesh_asset = if alternate {
                    None
                } else {
                    Some("fixture-cube".into())
                };
                object.shape = if alternate {
                    CanvasSceneShape::Sphere
                } else {
                    CanvasSceneShape::Cube
                };
            }
        }
        ChangeCase::Asset => {
            let mesh = &mut assets.meshes[0];
            mesh.revision += 1;
            let mut vertices = mesh.vertices.to_vec();
            vertices[0].position[0] = if alternate { 1.1 } else { 1.0 };
            mesh.vertices = vertices.into();
            renderer.set_assets(assets);
            return Ok(());
        }
    }
    if args.delta {
        let updates = changed_indices
            .iter()
            .map(|&index| &scene.objects[index])
            .map(|object| CanvasInstanceUpdate {
                object_id: object.id.clone(),
                position: matches!(case, ChangeCase::Transform).then_some(object.position),
                selected: matches!(case, ChangeCase::Selection).then_some(object.selected),
                material_surface: matches!(case, ChangeCase::Material)
                    .then(|| object.material.inline_surface.clone()),
                ..Default::default()
            })
            .collect();
        let base_revision = renderer.scene_revision();
        renderer
            .apply_instance_delta(&CanvasInstanceDelta {
                base_revision,
                revision: base_revision + 1,
                updates,
            })
            .map_err(|e| e.to_string())?;
    } else {
        renderer.set_scene(scene);
    }
    Ok(())
}
