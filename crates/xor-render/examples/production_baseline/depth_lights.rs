//! 固定分层几何和灯光；XY/Z对照共用同一场景、相机、颜色和输出质量。

use super::super::arguments::{Arguments, LightLayout, LightOrder};
use xor_render::canvas_scene::{
    CanvasLightKind, CanvasProjection, CanvasSceneCamera, CanvasSceneLight, CanvasSceneSnapshot,
};

#[path = "depth_lights/validation.rs"]
mod validation;
pub(super) use validation::{validate, validate_gpu};

const DEPTHS: [f32; 8] = [4.0, 12.0, 36.0, 108.0, 324.0, 972.0, 2916.0, 8748.0];

pub(super) fn configure(scene: &mut CanvasSceneSnapshot, args: &Arguments) {
    scene.camera = Some(CanvasSceneCamera {
        cull_mask: xor_render::canvas_scene::CanvasLayerMask::default_camera(),
        position: [0.0; 3],
        rotation_degrees: [0.0; 3],
        target: Some([0.0, 0.0, -1.0]),
        up: Some([0.0, 1.0, 0.0]),
        projection: CanvasProjection::Perspective {
            vertical_fov_degrees: 60.0,
            near: 0.1,
            far: 100_000.0,
        },
    });
    let per_layer = scene.objects.len().div_ceil(DEPTHS.len()).max(1);
    let columns = (per_layer as f64).sqrt().ceil() as usize;
    let rows = per_layer.div_ceil(columns);
    for (index, object) in scene.objects.iter_mut().enumerate() {
        let depth = DEPTHS[index / per_layer];
        let cell = index % per_layer;
        // 各层投影错开，避免近层将所有深层完全挡住；几何保持共享cube。
        let layer_offset = (index / per_layer) as f32 * 0.015;
        object.position = [
            ((cell % columns) as f32 / columns as f32 - 0.48 + layer_offset) * depth * 0.85,
            ((cell / columns) as f32 / rows as f32 - 0.48 + layer_offset) * depth * 0.85,
            -depth,
        ];
        let scale = depth * 0.16 / columns.max(rows) as f32;
        object.scale = [scale; 3];
        object.material.inline_surface.base_color = [0.55, 0.4, 0.25, 1.0];
    }
    // 分块只重排同一原始灯集合，保留原ID及每行数值，不改画质配置。
    let indices: Vec<_> = match args.light_order {
        LightOrder::Interleaved => (0..args.local_lights).collect(),
        LightOrder::Grouped => (0..DEPTHS.len())
            .flat_map(|layer| (layer..args.local_lights).step_by(DEPTHS.len()))
            .collect(),
    };
    scene.lights = indices
        .into_iter()
        .map(|index| {
            let depth = DEPTHS[index % DEPTHS.len()];
            let mut light =
                CanvasSceneLight::new(format!("baseline-light-{index}"), CanvasLightKind::Point);
            light.position = [0.0, 0.0, -depth * 0.85];
            light.range = match args.light_layout {
                LightLayout::Layered => depth * 0.6,
                LightLayout::Full => 30_000.0,
            };
            light.color = [0.5, 0.35, 0.2];
            light.intensity = 4000.0 / args.local_lights as f32;
            light
        })
        .collect();
}
