//! 使用原business输入的fresh对照；不对已乘Tint作GPU逆除。
use super::super::{fixture as f, *};
use crate::canvas_scene::{CanvasGizmoMode, CanvasInstanceDelta, CanvasInstanceUpdate};

pub(super) struct Input<'a> {
    pub context: &'a Arc<GpuContext>,
    pub scene: &'a CanvasSceneSnapshot,
    pub assets: &'a RenderAssetSnapshot,
    pub config: ProductionRendererConfig,
    pub requests: &'a [RenderCanvasRequest],
}

impl Input<'_> {
    pub(super) fn verify(&self, shared: &mut WgpuCanvasRenderer, actual: &f::Capture, label: &str) {
        let mut neutral = self.scene.clone();
        neutral
            .objects
            .iter_mut()
            .for_each(|object| object.selected = false);
        let mut reference = f::renderer(self.context, &neutral, self.assets, self.config);
        reference.set_gizmo_mode(CanvasGizmoMode::Hidden);
        let expected = f::draw(&mut reference, self.context, self.requests);
        f::equal_rect(
            &format!("e50-game-{label}-neutral"),
            actual,
            &expected,
            self.requests[1].rect,
        );
        assert_ne!(
            f::rect_bytes(&actual.hdr, self.requests[2].rect, 8),
            f::rect_bytes(&expected.hdr, self.requests[2].rect, 8),
            "Scene选中仍必须产生实际Tint/边线"
        );
        // Game强制真实surface，Scene全局Wireframe不能把Game退化为空或边线。
        shared.set_display_style(CanvasDisplayStyle::Wireframe);
        let wireframe = f::draw(shared, self.context, self.requests);
        f::equal_rect(
            &format!("e50-game-{label}-wireframe"),
            &wireframe,
            &expected,
            self.requests[1].rect,
        );
        shared.set_display_style(CanvasDisplayStyle::Shaded);
        let revision = shared.scene_revision();
        shared
            .apply_instance_delta(&CanvasInstanceDelta {
                base_revision: revision,
                revision: revision + 1,
                updates: vec![CanvasInstanceUpdate {
                    object_id: "selected".into(),
                    selected: Some(false),
                    ..Default::default()
                }],
            })
            .unwrap();
        let changed = f::draw(shared, self.context, self.requests);
        f::equal_rect(
            &format!("e50-game-{label}-delta"),
            &changed,
            &expected,
            self.requests[1].rect,
        );
        // 工具可随选中对象移除；属性行的business tint仍应等于fresh作者原始输入。
        let mut fresh = f::renderer(self.context, &neutral, self.assets, self.config);
        let fresh = f::draw(&mut fresh, self.context, self.requests);
        f::equal_rect(
            &format!("e50-scene-{label}-delta"),
            &changed,
            &fresh,
            self.requests[2].rect,
        );
    }
}
