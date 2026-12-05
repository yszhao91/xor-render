//! 无Storage路线实际Attributes144热Delta，完整整数不回退为浮点。
use super::{
    super::{fixture as f, *},
    assert_hot, delta, fresh, input,
};
pub(super) fn verify() {
    let context = f::context(true);
    let (mut scene, assets) = input();
    scene.lights.truncate(5);
    let config = f::config();
    let mut actual = f::renderer(&context, &scene, &assets, config);
    let before = f::draw(&mut actual, &context);
    let input = &actual.scene.instance_buffers;
    let owner = (
        input.attribute_buffer().unwrap().clone(),
        input.attribute_lease().unwrap().clone(),
    );
    let original = f::attribute_words(&actual, &context, "e51-attributes-delta-before");
    scene.objects[0].lighting_layers = CanvasLayerMask::NONE;
    delta(&mut actual, &scene.objects[0]);
    let changed = f::draw(&mut actual, &context);
    assert_hot(&actual, 144);
    f::save("e51-life-attributes144-hot", &actual, &changed);
    assert_eq!(
        &owner.0,
        actual.scene.instance_buffers.attribute_buffer().unwrap()
    );
    assert!(owner
        .1
        .same_allocation(actual.scene.instance_buffers.attribute_lease().unwrap()));
    let mut expected = original;
    expected[33] = 0;
    assert_eq!(
        f::attribute_words(&actual, &context, "e51-attributes-delta-after"),
        expected,
        "整行144B实际写入仅改变offset132整数"
    );
    assert_ne!(before.hdr, changed.hdr);
    fresh(
        &context,
        &scene,
        &assets,
        config,
        &changed,
        "e51-attributes-delta-fresh",
    );
}
