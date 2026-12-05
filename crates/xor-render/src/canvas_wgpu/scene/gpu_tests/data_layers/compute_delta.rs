//! 同一个空间合同的真实对象层Delta：树、页和所有输入Buffer保持原owner。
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
    fixture::draw(renderer, context);
    let tree = renderer
        .scene
        .visibility
        .as_ref()
        .unwrap()
        .scene
        .as_ref()
        .unwrap()
        .test_admission_buffers();
    let input = &renderer.scene.instance_buffers;
    let buffers = input.storage_buffers().unwrap();
    let leases = input.storage_leases().unwrap();
    let tables: [_; 4] =
        std::array::from_fn(|index| (buffers[index].clone(), leases[index].clone()));
    let bounds = (
        input.bounds_buffer().unwrap().clone(),
        input.bounds_lease().unwrap().clone(),
    );
    let pages = Arc::clone(renderer.scene.geometry_pages.layout());
    let before = fixture::words(context, &tables[3].0, "layers-spatial-delta-meta-before");
    let base_revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision,
            revision: base_revision + 1,
            updates: vec![CanvasInstanceUpdate {
                object_id: "near".into(),
                layers: Some(CanvasLayerMask::NONE),
                ..Default::default()
            }],
        })
        .unwrap();
    scene
        .objects
        .iter_mut()
        .find(|object| object.id == "near")
        .unwrap()
        .layers = CanvasLayerMask::NONE;
    let actual = fixture::draw(renderer, context);
    super::lifecycle_support::assert_layers_only(renderer);
    let current = renderer
        .scene
        .visibility
        .as_ref()
        .unwrap()
        .scene
        .as_ref()
        .unwrap()
        .test_admission_buffers();
    assert_eq!(
        tree, current,
        "真实空间tree/catalog/visible/args不能随层Delta换Buffer"
    );
    assert!(Arc::ptr_eq(&pages, renderer.scene.geometry_pages.layout()));
    let input = &renderer.scene.instance_buffers;
    for (index, buffer) in input.storage_buffers().unwrap().into_iter().enumerate() {
        assert_eq!(buffer, &tables[index].0);
        assert_eq!(
            input.storage_leases().unwrap()[index].id(),
            tables[index].1.id()
        );
    }
    assert_eq!(input.bounds_buffer().unwrap(), &bounds.0);
    assert_eq!(input.bounds_lease().unwrap().id(), bounds.1.id());
    let after = fixture::words(
        context,
        input.storage_buffers().unwrap()[3],
        "layers-spatial-delta-meta-after",
    );
    let mut expected = before;
    expected[4] = 0;
    assert_eq!(after, expected, "实际Meta32只有layer整数变化");
    super::compute_observation::verify_base(
        context,
        renderer,
        scene,
        u32::MAX,
        "layers-spatial-delta",
    );
    let mut fresh = fixture::renderer(context, scene, assets, config);
    let reference = fixture::draw(&mut fresh, context);
    fixture::equal("layers-spatial-delta-fresh", &actual, &reference);
    fixture::save("layers-spatial-delta", renderer, &actual);
}
