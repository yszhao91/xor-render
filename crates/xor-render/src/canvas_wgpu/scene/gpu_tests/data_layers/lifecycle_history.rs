//! mask改变完整view身份；NoRender和未提交Select都不能推进真实GPU历史。
use super::lifecycle_support as support;
use super::*;
use crate::canvas_scene::CanvasProjection;

pub(super) fn masks(
    actual: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &mut CanvasSceneSnapshot,
) -> fixture::Capture {
    // 同相机view身份切mask，再回到4.0投影的.8T与T之间必须冷base，不能借旧粗层。
    fixture::mask(scene, 1 << 31);
    actual.set_scene(scene);
    fixture::draw(actual, context);
    let (selected, before_history, before_params, stride) =
        support::state(actual, context, "layers-life-high-prime");
    assert_eq!(selected[0], 1);
    fixture::mask(scene, 0);
    actual.set_scene(scene);
    let unsubmitted = fixture::encode(actual, context).unwrap();
    let (_, pending_history, _, _) =
        support::state(actual, context, "layers-life-mask-unsubmitted");
    assert_eq!(pending_history, before_history, "未提交Select不推进历史");
    super::super::scene_msaa::fixture::encode(
        actual,
        context,
        fixture::EXTENT,
        &[],
        1,
        true,
        false,
    )
    .unwrap()
    .submit(context);
    let (_, no_render_history, _, _) =
        support::state(actual, context, "layers-life-mask-no-render");
    assert_eq!(
        no_render_history, before_history,
        "NoRender实际Copy回放也不能执行Select"
    );
    assert!(actual.scene.lod_active_views.iter().all(|active| !*active));
    drop(unsubmitted);
    fixture::draw(actual, context);
    let (selected, history, params, _) = support::state(actual, context, "layers-life-mask-zero");
    assert_eq!(selected[0], 0);
    assert_eq!(
        support::history_row(&history, &params, stride, 1, 0),
        &[0; 8]
    );
    assert_ne!(
        &params[53..55],
        &before_params[53..55],
        "完整mask改变真实history token"
    );
    fixture::mask(scene, 1 << 31);
    scene.camera.as_mut().unwrap().projection = CanvasProjection::Orthographic {
        vertical_size: 4.0,
        near: 0.1,
        far: 100.0,
    };
    actual.set_scene(scene);
    let restored = fixture::draw(actual, context);
    let (selected, _, _, _) = support::state(actual, context, "layers-life-cold-return");
    assert_eq!(
        selected[0], 0,
        "65*.125/4=2.03125>.8T，返回mask不能继承旧coarse"
    );
    fixture::save("layers-life-cold-return", actual, &restored);

    restored
}
