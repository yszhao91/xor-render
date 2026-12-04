//! Ready 内容切面发布走原世界源事务，不创建第二场景库、GPU 缓存或 PSO。
use crate::canvas::RenderCanvasRequest;
use crate::canvas_scene::CanvasProjection;
use crate::canvas_tiles::{CanvasTileOptions, CanvasTileScene, CanvasTileUpdate};
use crate::canvas_wgpu::WgpuCanvasRenderer;
use crate::canvas_world::CanvasWorldFrame;
use std::collections::{HashMap, HashSet};
use xor_terrain_streaming::hierarchy::{TileProjection, TileView};

impl WgpuCanvasRenderer {
    /// 冷发布：视点/层次切面/Ready 集合变化时调用；稳定帧仍用原 render_world 入口。
    /// Ready 声明由资产 Owner 保证完整依赖，本边界额外阻止缺网格时退化为基础几何。
    /// 多视图取细化并集；本阶段保守遍历，最终视锥/遮挡仍由既有 GPU 可见性链处理。
    pub fn set_tiled_world_scene(
        &mut self,
        source: CanvasTileScene<'_>,
        requests: &[RenderCanvasRequest<f64>],
        frame: CanvasWorldFrame,
        options: CanvasTileOptions,
    ) -> Result<CanvasTileUpdate, String> {
        let mut ids: HashSet<&str> = HashSet::new();
        for object in &source.base.objects {
            if !ids.insert(&object.id) {
                return Err("基础场景含重复对象身份".into());
            }
        }
        let meshes: HashSet<&str> = self
            .asset_snapshot
            .meshes
            .iter()
            .map(|m| m.key.as_str())
            .collect();
        let mut contents = HashMap::new();
        for content in source.contents {
            if source
                .hierarchy
                .nodes()
                .get(content.tile)
                .is_none_or(|n| n.content.is_none())
                || content.objects.is_empty()
                || contents.insert(content.tile, content.objects).is_some()
            {
                return Err("瓦片 Ready 内容节点无效、重复或没有几何".into());
            }
            for object in content.objects {
                if !ids.insert(&object.id)
                    || !object.visible
                    || !object.renderable
                    || !object
                        .mesh_asset
                        .as_deref()
                        .is_some_and(|key| meshes.contains(key))
                {
                    return Err(format!(
                        "瓦片对象 {} 身份重复、不可绘或网格未 Ready",
                        object.id
                    ));
                }
            }
        }
        let views = requests
            .iter()
            .map(|request| {
                let camera = request
                    .view_camera
                    .as_ref()
                    .map(|v| v.camera)
                    .or(source.base.camera)
                    .ok_or("瓦片选择需要显式世界相机")?;
                // 即使资源尚未就绪，也不能把非法相机当作正常加载中。
                frame.local_camera(camera).map_err(|e| e.to_string())?;
                let projection = match camera.projection {
                    CanvasProjection::Perspective {
                        vertical_fov_degrees,
                        ..
                    } => TileProjection::Perspective {
                        vertical_fov_radians: f64::from(vertical_fov_degrees).to_radians(),
                    },
                    CanvasProjection::Orthographic { vertical_size, .. } => {
                        TileProjection::Orthographic {
                            vertical_size: f64::from(vertical_size),
                        }
                    }
                };
                Ok(TileView {
                    position: camera.position,
                    height_pixels: request.rect.height,
                    projection,
                    maximum_error_pixels: options.maximum_error_pixels,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let selection = source.hierarchy.select(
            &views,
            options.budget,
            |tile| contents.contains_key(&tile),
            |_, _| true,
        )?;
        if !selection.complete {
            return Ok(CanvasTileUpdate {
                selection,
                scene_changed: false,
            });
        }
        let mut scene = source.base.clone();
        for index in &selection.selected {
            scene.objects.extend_from_slice(contents[index]);
        }
        let scene_changed = self
            .set_world_scene(&scene, frame)
            .map_err(|e| e.to_string())?;
        Ok(CanvasTileUpdate {
            selection,
            scene_changed,
        })
    }
}
