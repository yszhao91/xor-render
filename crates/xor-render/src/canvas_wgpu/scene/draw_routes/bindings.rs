//! 单次光栅循环内的连续绑定。循环之间、视图之间和级联之间绝不共享。
use super::super::{mesh::GeometryPageSlot, SceneRenderer};
use crate::{canvas_wgpu::uploads::FrameUploads, production::RenderWorkStats};

#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct RasterBindings<'a> {
    pipeline: Option<&'a wgpu::RenderPipeline>,
    page: Option<GeometryPageSlot>,
    surface: bool,
    depth: bool,
    packed: bool,
}

fn changed<T: PartialEq>(current: &mut Option<T>, next: T) -> bool {
    if current.as_ref() == Some(&next) {
        return false;
    }
    *current = Some(next);
    true
}

impl<'a> RasterBindings<'a> {
    /// 同一段只消费一种索引视图，主图及需缓存基色的生产者固定使用原始视图。
    pub(in crate::canvas_wgpu::scene) fn surface() -> Self {
        Self {
            surface: true,
            ..Self::default()
        }
    }

    /// 投影及预写每段独立缓存。分离光照不应强制阴影携带主图 UV1。
    pub(in crate::canvas_wgpu::scene) fn depth(scene: &SceneRenderer) -> Self {
        let depth = scene
            .pipelines
            .split
            .as_ref()
            .is_none_or(|p| p.depth_stream);
        Self {
            depth,
            ..Self::surface()
        }
    }

    /// 同一页从纯位置投影切回遮罩时，必须重绑原 VB。索引视图保持不变。
    pub(in crate::canvas_wgpu::scene) fn positions(&mut self, packed: bool) {
        if self.packed != packed {
            self.page = None;
            self.packed = packed;
        }
    }

    /// 只有物理页确实上传且投影管线已准入时使用独立位置。跨页回退重新选择原始 ABI。
    pub(in crate::canvas_wgpu::scene) fn caster(
        &mut self,
        scene: &SceneRenderer,
        page: GeometryPageSlot,
        opaque_wind: bool,
    ) -> bool {
        let packed = opaque_wind
            && scene.pipelines.split.as_ref().is_some_and(|p| p.packed)
            && !scene.mesh.geometry_pages[page.0 as usize]
                .positions
                .is_empty();
        self.positions(packed);
        packed
    }

    /// 比较实际设备对象。相同光栅参数的不同作者程序仍须重绑。
    pub(in crate::canvas_wgpu::scene) fn pipeline(
        &mut self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &'a wgpu::RenderPipeline,
        work: &mut RenderWorkStats,
    ) -> bool {
        if !changed(&mut self.pipeline, pipeline) {
            return false;
        }
        pass.set_pipeline(pipeline);
        work.pipeline_bind_calls += 1;
        true
    }

    /// 同一不可变目录同一页的 VB0/IB 及蒙皮来源不变；第一次绑定已保活本帧租约。
    /// 若中途有外部绘制覆盖这些槽位，调用方须重新开始一段。
    pub(in crate::canvas_wgpu::scene) fn geometry(
        &mut self,
        scene: &SceneRenderer,
        page: GeometryPageSlot,
        pass: &mut wgpu::RenderPass<'_>,
        uploads: &mut FrameUploads<'_>,
        work: &mut RenderWorkStats,
    ) {
        if changed(&mut self.page, page) {
            let p = &scene.mesh.geometry_pages[page.0 as usize];
            let first = if self.depth && p.depth_offset != 0 {
                p.depth_offset
            } else if self.surface
                && !scene.pipelines.surface_memo
                && scene.pipelines.split.is_none()
            {
                p.surface_offset
            } else {
                0
            };
            let offset = if self.packed {
                debug_assert!(self.depth && !p.positions.is_empty());
                size_of_val(p.indices.as_slice()) as u64
            } else {
                0
            };
            scene
                .geometry_pages
                .bind_from(page, first, offset, pass, uploads);
            work.geometry_page_bind_calls += 1;
        }
    }
}

#[cfg(test)]
#[test]
fn consecutive_state_changes_keep_returning_pages_and_reset_every_slice() {
    for _ in 0..2 {
        let mut active = None;
        let issued = [0, 0, 2, 2, 0, 1, 0]
            .into_iter()
            .filter(|&page| changed(&mut active, GeometryPageSlot(page)))
            .collect::<Vec<_>>();
        assert_eq!(issued, [0, 2, 0, 1, 0]);
    }
}

#[cfg(test)]
#[test]
fn switching_vertex_views_on_one_page_invalidates_the_binding() {
    let mut state = RasterBindings::surface();
    state.page = Some(GeometryPageSlot(3));
    state.positions(true);
    assert_eq!(state.page, None);
    state.page = Some(GeometryPageSlot(3));
    state.positions(true);
    assert_eq!(state.page, Some(GeometryPageSlot(3)));
    state.positions(false);
    assert_eq!(state.page, None);
}
