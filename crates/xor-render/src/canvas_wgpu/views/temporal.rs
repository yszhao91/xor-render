//! 作者相机保持稳定；只有实际光栅VP抖动，剔除包含完整亚像素包络。
use super::{FrameView, FrameViewsPlan, ViewCamera};
use crate::{canvas::RenderCanvasProfile, production::TemporalAaMode};
use rcmg_core::Mat4;
use rcmg_game::Vec4;

impl FrameView {
    pub(in crate::canvas_wgpu) fn raster_camera(self) -> ViewCamera {
        self.raster_camera
    }
    pub(in crate::canvas_wgpu) fn raster_jitter_pixels(self) -> [f32; 2] {
        self.raster_jitter_pixels
    }
    /// 扩大语义投影的XY包络，覆盖任意±0.5px抖动；Z与LOD误差不改变。
    pub(in crate::canvas_wgpu) fn cull_view_projection(self) -> Mat4 {
        if !self.temporal_aa {
            return self.camera.view_projection();
        }
        let [w, h] = [self.rect.width as f32, self.rect.height as f32];
        let envelope = Mat4::from_cols(
            Vec4::new(w / (w + 1.0), 0.0, 0.0, 0.0),
            Vec4::new(0.0, h / (h + 1.0), 0.0, 0.0),
            Vec4::new(0.0, 0.0, 1.0, 0.0),
            Vec4::new(0.0, 0.0, 0.0, 1.0),
        );
        envelope * self.camera.view_projection()
    }
}

impl FrameViewsPlan {
    /// 成功Render编码使用一个有界相位；取消候选不得成为历史，NoRender不推进。
    pub(in crate::canvas_wgpu) fn with_temporal_aa(
        mut self,
        mode: TemporalAaMode,
        ordinal: u64,
    ) -> Self {
        if mode == TemporalAaMode::Disabled {
            return self;
        }
        for view in &mut self.views {
            if !matches!(
                view.profile,
                RenderCanvasProfile::Scene3D | RenderCanvasProfile::Game
            ) {
                continue;
            }
            view.temporal_aa = true;
            view.raster_jitter_pixels = jitter_pixels(ordinal);
            view.raster_camera = view.camera.jittered(view.raster_jitter_pixels);
            view.auxiliary_outputs.depth = true;
            view.auxiliary_outputs.object_id = true;
            view.auxiliary_outputs.motion_vectors = true;
            view.auxiliary_outputs.normal_roughness |= mode == TemporalAaMode::TaaSsil;
        }
        self
    }
    pub(in crate::canvas_wgpu) fn has_temporal_aa_views(&self) -> bool {
        self.views.iter().any(|view| view.temporal_aa)
    }
}

impl ViewCamera {
    fn jittered(mut self, [x, y]: [f32; 2]) -> Self {
        let shift = Mat4::from_cols(
            Vec4::new(1.0, 0.0, 0.0, 0.0),
            Vec4::new(0.0, 1.0, 0.0, 0.0),
            Vec4::new(0.0, 0.0, 1.0, 0.0),
            Vec4::new(
                2.0 * x / self.extent[0] as f32,
                -2.0 * y / self.extent[1] as f32,
                0.0,
                1.0,
            ),
        );
        self.projection = shift * self.projection;
        self.view_projection = shift * self.view_projection;
        self.inverse_projection = self.projection.inverse();
        self.inverse_view_projection = self.view_projection.inverse();
        self
    }
}

fn jitter_pixels(ordinal: u64) -> [f32; 2] {
    let index = ordinal % 8 + 1;
    [halton(index, 2) - 0.5, halton(index, 3) - 0.5]
}
fn halton(mut index: u64, base: u64) -> f32 {
    let mut value = 0.0;
    let mut weight = 1.0;
    while index != 0 {
        weight /= base as f32;
        value += (index % base) as f32 * weight;
        index /= base;
    }
    value
}
