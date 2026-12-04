//! Count和原Visibility共用真实消费者需求；不能为无消费者帧准入额外七Buffer。
use crate::canvas_wgpu::{scene::mesh::SceneMesh, views::FrameViewsPlan};
use crate::{canvas::RenderCanvasProfile, canvas_scene::CanvasDisplayStyle};

pub(super) struct DrawCountDemand<'a> {
    pub(super) views: &'a FrameViewsPlan,
    pub(super) display_style: CanvasDisplayStyle,
    pub(super) edges_share_tone: bool,
    pub(super) has_highlight_edges: bool,
}

impl DrawCountDemand<'_> {
    pub(super) fn has_indirect_views(&self) -> bool {
        self.views
            .views()
            .iter()
            .any(|v| v.profile != RenderCanvasProfile::Cad)
    }

    /// 冷目录缓存各route是否含Count chunk，稳态不扫描R或分配新目录。
    pub(super) fn active(
        &self,
        mesh: &SceneMesh,
        lod: &super::super::SceneLodPlan,
        lod_enabled: bool,
        routes: [bool; 3],
    ) -> [bool; super::super::MAX_VIEWPORTS] {
        std::array::from_fn(|slot| {
            self.views.views().get(slot).is_some_and(|view| {
                if view.profile == RenderCanvasProfile::Cad
                    || mesh.instances.is_empty()
                    || (lod_enabled && !lod.draw_count_view_active(slot))
                {
                    return false;
                }
                let style = if view.profile == RenderCanvasProfile::Game {
                    CanvasDisplayStyle::Shaded
                } else {
                    self.display_style
                };
                let surface = routes[usize::from(style == CanvasDisplayStyle::Wireframe)];
                let edges = routes[2]
                    && self.edges_share_tone
                    && (style != CanvasDisplayStyle::Shaded
                        || (view.highlight_interactions() && self.has_highlight_edges));
                surface || edges
            })
        })
    }
}

pub(in crate::canvas_wgpu::scene) fn needs_visibility(
    mesh: &SceneMesh,
    views: &FrameViewsPlan,
    display_style: CanvasDisplayStyle,
    edges_share_tone: bool,
    has_highlight_edges: bool,
) -> bool {
    let game_shaded = views
        .views()
        .iter()
        .any(|v| v.profile == RenderCanvasProfile::Game);
    ((display_style != CanvasDisplayStyle::Wireframe || game_shaded) && mesh.has_opaque_surfaces)
        || mesh.has_always_shaded
        || (edges_share_tone
            && (display_style != CanvasDisplayStyle::Shaded
                || (has_highlight_edges
                    && views
                        .views()
                        .iter()
                        .any(|view| view.highlight_interactions()))))
}
