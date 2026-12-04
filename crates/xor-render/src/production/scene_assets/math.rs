//! 冷数学门禁复用作者相机/位姿权威，不把serde成功当作数值合法。
use super::{invalid, RenderSceneAssetsError};
use crate::canvas_scene::CanvasSceneSnapshot;
use std::collections::HashSet;

pub(super) fn validate(scene: &CanvasSceneSnapshot) -> Result<(), RenderSceneAssetsError> {
    scene
        .environment
        .validate()
        .map_err(|error| invalid("环境", "", error))?;
    if let Some(weather) = &scene.environment.weather {
        weather
            .validate_sun(&scene.lights)
            .map_err(|error| invalid("天气主光", "", error))?;
    }
    if let Some(camera) = scene.camera {
        crate::canvas::author_camera::validate_author_camera(camera)
            .map_err(|reason| invalid("相机", "", reason))?;
    }
    let mut ids = HashSet::new();
    for object in &scene.objects {
        if object.id.trim().is_empty() || !ids.insert(object.id.as_str()) {
            return Err(invalid("对象", &object.id, "ID必须非空且唯一"));
        }
        crate::canvas_scene::transform::validate_object_fields(object)
            .map_err(|reason| invalid("对象", &object.id, reason))?;
        if object.keeps_render_geometry() {
            let transform = crate::canvas_scene::transform::instance_transform(
                object.position,
                object.rotation_degrees,
                object.scale,
            );
            if !crate::canvas::author_camera::finite_matrix(transform)
                || !crate::canvas::author_camera::finite_matrix(transform.inverse())
            {
                return Err(invalid(
                    "对象",
                    &object.id,
                    "变换及法线逆矩阵必须有限且可逆",
                ));
            }
        }
        if object
            .pick_path
            .iter()
            .flatten()
            .chain(object.pick_triangles.iter().flatten().flatten())
            .any(|v| !v.is_finite())
        {
            return Err(invalid("拾取几何", &object.id, "坐标必须有限"));
        }
    }
    let mut ids = HashSet::new();
    for light in &scene.lights {
        if light.id.trim().is_empty() || !ids.insert(light.id.as_str()) {
            return Err(invalid("灯光", &light.id, "ID必须非空且唯一"));
        }
        if light.enabled {
            crate::canvas_scene::light_validation::validate_light_fields(light)
                .map_err(|reason| invalid("灯光", &light.id, reason))?;
        }
    }
    Ok(())
}
