//! 真实active views确定后的Count联合准入桥；NoRender不构造新Count资源。
mod demand;
mod execution;
mod graph;
mod planning;
pub(super) use demand::needs_visibility;

use super::draw_count::{AdmittedDrawCountPlan, DrawCountSourceKind};
use crate::canvas_wgpu::resource_budget::ResourceLease;
use crate::production::DrawCountGraphLayout;
use std::sync::Arc;

pub(in crate::canvas_wgpu) struct SceneDrawCountPlan {
    replacement: Option<AdmittedDrawCountPlan>,
    source_kind: Option<DrawCountSourceKind>,
    source_lease: Option<ResourceLease>,
    active_views: [bool; super::MAX_VIEWPORTS],
    graph: Arc<DrawCountGraphLayout>,
}

impl SceneDrawCountPlan {
    pub(in crate::canvas_wgpu) fn needs_program(&self) -> bool {
        self.replacement.is_some()
    }

    pub(in crate::canvas_wgpu) fn graph_layout(&self) -> &Arc<DrawCountGraphLayout> {
        &self.graph
    }

    fn disabled() -> Self {
        Self {
            replacement: None,
            source_kind: None,
            source_lease: None,
            active_views: [false; super::MAX_VIEWPORTS],
            graph: Arc::new(DrawCountGraphLayout::default()),
        }
    }
}
