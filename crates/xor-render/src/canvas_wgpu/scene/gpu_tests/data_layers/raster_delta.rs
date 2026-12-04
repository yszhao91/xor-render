//! 同一个Attributes合同的真实144B层Delta，完整整数在顶点输入中更新。
use super::*;
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};

pub(super) fn verify(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &mut CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) {
    fixture::mask(scene, u32::MAX);
    renderer.set_scene(scene);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    let before = fixture::draw(renderer, context);
    let input = &renderer.scene.instance_buffers;
    let owner = (
        input.attribute_buffer().unwrap().clone(),
        input.attribute_lease().unwrap().clone(),
    );
    let pages = Arc::clone(renderer.scene.geometry_pages.layout());
    let id = "coverage-0-true";
    let base_revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision,
            revision: base_revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: id.into(),
                layers: Some(CanvasLayerMask::NONE),
                ..Default::default()
            }],
        })
        .unwrap();
    scene
        .objects
        .iter_mut()
        .find(|object| object.id == id)
        .unwrap()
        .layers = CanvasLayerMask::NONE;
    let actual = fixture::draw(renderer, context);
    let d = renderer.diagnostics();
    assert_eq!(
        d.uploaded_instance_bytes, 144,
        "实际属性入口逐draw完整144B行"
    );
    assert_eq!(d.instance_records_updated, 1);
    assert_eq!(
        d.uploaded_vertex_bytes
            + d.uploaded_index_bytes
            + d.uploaded_bounds_bytes
            + d.uploaded_material_parameter_bytes,
        0
    );
    assert!(!d.scene_mesh_rebuilt);
    assert!(!d.scene_bounds_rebuilt);
    assert_eq!(
        renderer.scene.instance_buffers.attribute_buffer().unwrap(),
        &owner.0
    );
    assert_eq!(
        renderer
            .scene
            .instance_buffers
            .attribute_lease()
            .unwrap()
            .id(),
        owner.1.id()
    );
    assert!(Arc::ptr_eq(&pages, renderer.scene.geometry_pages.layout()));
    let mut fresh = fixture::renderer(context, scene, assets, config);
    let reference = fixture::draw(&mut fresh, context);
    fixture::equal("layers-raster-attributes-layer-delta", &actual, &reference);
    assert_ne!(before.hdr, actual.hdr, "最高位实际对象必须在层Delta后消失");
    fixture::save("layers-raster-attributes-layer-delta", renderer, &actual);
}
