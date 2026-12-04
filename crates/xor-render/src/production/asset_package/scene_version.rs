//! 当前包场景准入；所有旧派生产物明确要求从作者源重建。
use super::RenderAssetPackageError as Error;
use crate::canvas_scene::CanvasSceneSnapshot;

pub fn validate_render_scene_package_version(
    scene: &CanvasSceneSnapshot,
    version: u32,
) -> Result<(), Error> {
    super::version::validate(version)?;
    crate::canvas_scene::validate_particle_emitters(&scene.particle_emitters)
        .map_err(|e| Error::invalid("粒子场景", "", e))?;
    crate::canvas_scene::validate_terrain_directory(scene)
        .map_err(|e| Error::invalid("地形场景", "", e))?;
    crate::canvas_scene::validate_hlod_groups(scene)
        .map_err(|e| Error::invalid("场景HLOD", "", e))?;
    crate::canvas_scene::validate_reflection_probe_directory(&scene.reflection_probes)
        .map_err(|e| Error::invalid("场景反射探针", "", e))?;
    for object in &scene.objects {
        if let Some(wind) = object.wind {
            wind.validate()
                .map_err(|e| Error::invalid("场景风动", &object.id, e))?;
        }
    }
    for light in &scene.lights {
        light
            .local_shadow
            .validate()
            .map_err(|reason| Error::invalid("局部阴影", &light.id, reason))?;
    }
    Ok(())
}
