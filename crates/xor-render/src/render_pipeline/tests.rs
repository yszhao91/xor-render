//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;
use crate::{DirectionalLight, LightColor, MeshData, Vertex};
use xor_asset::AssetId;

#[test]
fn test_render_pipeline_creation() {
    let pipeline = RenderPipeline::new();

    assert!(pipeline.camera().is_none());
    assert_eq!(pipeline.lights().len(), 0);
}

#[test]
fn test_set_camera() {
    let mut pipeline = RenderPipeline::new();
    let camera = Camera::default();

    pipeline.set_camera(camera);

    assert!(pipeline.camera().is_some());
}

#[test]
fn test_add_light() {
    let mut pipeline = RenderPipeline::new();
    let light = Light::Directional(DirectionalLight::default());

    pipeline.add_light(light);

    assert_eq!(pipeline.lights().len(), 1);
}

#[test]
fn test_remove_light() {
    let mut pipeline = RenderPipeline::new();
    let light = Light::Directional(DirectionalLight::default());

    pipeline.add_light(light);
    let removed = pipeline.remove_light(0);

    assert!(removed.is_some());
    assert_eq!(pipeline.lights().len(), 0);
}

#[test]
fn test_clear_lights() {
    let mut pipeline = RenderPipeline::new();
    pipeline.add_light(Light::Directional(DirectionalLight::default()));
    pipeline.add_light(Light::Directional(DirectionalLight::default()));

    pipeline.clear_lights();

    assert_eq!(pipeline.lights().len(), 0);
}

#[test]
fn test_add_render_target() {
    let mut pipeline = RenderPipeline::new();

    let rt_id = pipeline.add_render_target("color".to_string(), 1920, 1080);

    assert!(pipeline.get_render_target("color").is_some());
    assert_eq!(pipeline.get_render_target("color").unwrap(), rt_id);
}

#[test]
fn test_submit_renderable() {
    let mut pipeline = RenderPipeline::new();

    let mesh_id = AssetId::from_u64(1);
    let material_id = AssetId::from_u64(2);

    let vertices = vec![Vertex::new(
        [0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0],
        [1.0, 0.0, 0.0, 1.0],
    )];
    let indices = vec![0];

    pipeline
        .mesh_renderer_mut()
        .add_mesh(mesh_id, MeshData::new(vertices, indices));

    let renderable = Renderable::new(mesh_id, material_id);
    pipeline.submit_renderable(renderable);

    assert_eq!(pipeline.mesh_renderer().renderables().len(), 1);
}

#[test]
fn test_clear_renderables() {
    let mut pipeline = RenderPipeline::new();

    let mesh_id = AssetId::from_u64(1);
    let material_id = AssetId::from_u64(2);

    let vertices = vec![Vertex::new(
        [0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0],
        [1.0, 0.0, 0.0, 1.0],
    )];
    let indices = vec![0];

    pipeline
        .mesh_renderer_mut()
        .add_mesh(mesh_id, MeshData::new(vertices, indices));
    pipeline.submit_renderable(Renderable::new(mesh_id, material_id));

    pipeline.clear_renderables();

    assert_eq!(pipeline.mesh_renderer().renderables().len(), 0);
}

#[test]
fn test_prepare_frame_without_camera() {
    let mut pipeline = RenderPipeline::new();

    let result = pipeline.prepare_frame();

    assert!(result.is_err());
}

#[test]
fn test_prepare_frame_with_camera() {
    let mut pipeline = RenderPipeline::new();
    pipeline.set_camera(Camera::default());

    let result = pipeline.prepare_frame();

    assert!(result.is_ok());
    assert_eq!(result.unwrap().renderable_count, 0);
}

#[test]
fn test_stats() {
    let mut pipeline = RenderPipeline::new();
    pipeline.add_light(Light::Directional(DirectionalLight::default()));
    pipeline.add_render_target("color".to_string(), 1920, 1080);

    let stats = pipeline.stats();

    assert_eq!(stats.num_lights, 1);
    assert_eq!(stats.num_resources, 1);
}

#[test]
fn test_camera_mut() {
    let mut pipeline = RenderPipeline::new();
    pipeline.set_camera(Camera::default());

    if let Some(camera) = pipeline.camera_mut() {
        camera.set_position([1.0, 2.0, 3.0]);
    }

    assert_eq!(pipeline.camera().unwrap().position, [1.0, 2.0, 3.0]);
}

#[test]
fn test_multiple_lights() {
    let mut pipeline = RenderPipeline::new();

    pipeline.add_light(Light::Directional(DirectionalLight::default()));
    pipeline.add_light(Light::Directional(DirectionalLight::new(
        [1.0, 0.0, 0.0],
        LightColor::white(2.0),
    )));

    assert_eq!(pipeline.lights().len(), 2);
}
