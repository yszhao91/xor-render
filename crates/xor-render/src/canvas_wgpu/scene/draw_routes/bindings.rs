//! 单次光栅循环内的连续绑定。循环之间、视图之间和级联之间绝不共享。
use super::super::{mesh::GeometryPageSlot, SceneRenderer};
use crate::{canvas_wgpu::uploads::FrameUploads, production::RenderWorkStats};

#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct RasterBindings<'a> {
    pipeline: Option<&'a wgpu::RenderPipeline>,
    page: Option<GeometryPageSlot>,
    surface: bool,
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
            let first =
                if self.surface && !scene.pipelines.surface_memo && scene.pipelines.split.is_none()
                {
                    scene.mesh.geometry_pages[page.0 as usize].surface_offset
                } else {
                    0
                };
            scene.geometry_pages.bind_from(page, first, pass, uploads);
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
