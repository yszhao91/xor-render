//! 三种几何共享实际纹理/Storage绑定；显式相机使两个主图视口均包含所有候选。
use super::*;
use crate::canvas_scene::{CanvasProjection, CanvasSceneCamera, EnvironmentMode};
use crate::production::RenderAlphaMode;

pub(super) fn scene() -> CanvasSceneSnapshot {
    let mut scene = CanvasSceneSnapshot::default();
    scene.environment.mode = EnvironmentMode::Disabled;
    scene.camera = Some(CanvasSceneCamera {
        cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
        position: [0.0, 0.0, 5.0],
        target: Some([0.0; 3]),
        up: Some([0.0, 1.0, 0.0]),
        rotation_degrees: [0.0; 3],
        projection: CanvasProjection::Perspective {
            vertical_fov_degrees: 60.0,
            near: 0.1,
            far: 100.0,
        },
    });
    for (id, shape, x, color) in [
        ("cube", CanvasSceneShape::Cube, -0.4, [1.0, 0.1, 0.1, 1.0]),
        (
            "sphere",
            CanvasSceneShape::Sphere,
            0.0,
            [0.1, 1.0, 0.1, 1.0],
        ),
        ("plane", CanvasSceneShape::Plane, 0.4, [0.1, 0.1, 1.0, 1.0]),
    ] {
        let mut object = CanvasSceneObject::new(id, shape);
        object.position = [x, -0.15, 0.0];
        object.scale = [0.25; 3];
        object.rotation_degrees = [35.0, 15.0, 5.0];
        object.cast_shadows = false;
        object.material.inline_surface.double_sided = true;
        object.material.inline_surface.unlit = true;
        object.material.inline_surface.base_color = color;
        scene.objects.push(object);
    }
    // 近透明先于远透明输入，故意不按深度顺序；Mask也不能穿入Opaque合批范围。
    for (id, mode, z, alpha) in [
        ("blend-near", RenderAlphaMode::Blend, 0.8, 0.35),
        ("mask", RenderAlphaMode::Mask, 0.2, 0.25),
        ("blend-far", RenderAlphaMode::Blend, 0.4, 0.45),
    ] {
        let mut object = CanvasSceneObject::new(id, CanvasSceneShape::Cube);
        object.position = [0.0, 0.05, z];
        object.scale = [0.45; 3];
        object.cast_shadows = false;
        let surface = &mut object.material.inline_surface;
        surface.double_sided = true;
        surface.unlit = true;
        surface.alpha_mode = mode;
        surface.alpha_cutoff = 0.5;
        surface.base_color = if id == "blend-far" {
            [0.1, 0.2, 1.0, alpha]
        } else {
            [1.0, 0.2, 0.1, alpha]
        };
        scene.objects.push(object);
    }
    // 最窄主图半宽在最近包围盒处仍>1.1；所有输入的|x|界<.65，远离剔除边界。
    scene
}
