//! 仅当整个目标由同一个实色视口拥有，才允许用加载操作替代背景三角形。
use super::{
    FrameTargets, FrameUploads, FrameViewsPlan, RenderCanvasProfile, RenderWorkStats, SceneRenderer,
};

fn encode([r, g, b, a]: [f32; 4]) -> wgpu::Color {
    // 与 hdr_units.wgsl 的 encode_hdr 对齐，alpha 不缩放。
    let channel = |x: f32| f64::from((x * (1.0 / 64.0)).clamp(0.0, 65504.0));
    wgpu::Color {
        r: channel(r),
        g: channel(g),
        b: channel(b),
        a: f64::from(a),
    }
}

#[test]
fn clear_uses_the_scene_storage_unit() {
    let c = encode([64., -0.5, f32::MAX, 0.25]);
    assert_eq!([c.r, c.g, c.b, c.a], [1., 0., 65504., 0.25]);
    assert!(include_str!("../shaders/hdr_units.wgsl").contains("HDR_STORAGE_SCALE: f32 = 0.015625"));
}

impl SceneRenderer {
    pub(super) fn solid_background(
        &self,
        targets: &FrameTargets,
        views: &FrameViewsPlan,
        prefilled: bool,
    ) -> Option<wgpu::Color> {
        if prefilled
            || views.views().len() != 1
            || self.moon_bindings.is_some()
            || self.cloud_composite().is_some()
            || super::super::ScenePipelines::sky_under(self.config)
            || (cfg!(debug_assertions) && std::env::var_os("XOR_RENDER_DRAW_CLEAR").is_some())
        {
            return None;
        }
        let v = &views.views()[0];
        let slot = v.output_slot as usize;
        let rect = v.rect;
        let image = targets.hdr_attachment().texture();
        // sun_only 已核对两端环境 Disabled、无调试输出与天气；保留其它背景路径。
        if v.profile == RenderCanvasProfile::Cad
            || !self.view_uniforms.sun_only[slot]
            || rect.x != 0
            || rect.y != 0
            || rect.width != image.width()
            || rect.height != image.height()
        {
            return None;
        }
        Some(encode(self.view_uniforms.clear[slot]))
    }

    pub(super) fn draw_background<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        uploads: &mut FrameUploads<'_>,
        view: &crate::canvas_wgpu::views::FrameView,
        depth_test: bool,
    ) -> RenderWorkStats {
        let mut work = RenderWorkStats::default();
        let slot = view.output_slot as usize;
        let profile = view.profile;
        let clouds = self.cloud_composite();
        // CAD 视口由 xor-ui Canvas 提供稳定的中性底色；天空渐变只属于场景与游戏域。
        pass.set_pipeline(if profile == RenderCanvasProfile::Cad {
            &self.pipelines.cad_background
        } else if let Some((pipeline, _)) = clouds {
            pipeline
        } else if self.moon_bindings.is_some() {
            &self.pipelines.moon.as_ref().expect("已准入月面管线").gpu
        } else {
            &self.pipelines.sky
        });
        self.light_binding(slot).retain_resources(uploads);
        pass.set_bind_group(
            0,
            self.light_binding(slot).gpu(),
            &[self.view_uniforms.offset(view.output_slot)],
        );
        work.resource_bind_calls += 1;
        if profile != RenderCanvasProfile::Cad {
            if let Some((_, group)) = clouds {
                if let Some(moon) = &self.moon_bindings {
                    moon.bind(pass, uploads);
                    work.resource_bind_calls += 1;
                    pass.set_bind_group(2, group, &[]);
                } else {
                    pass.set_bind_group(1, group, &[]);
                }
                work.resource_bind_calls += 1;
            } else if let Some(moon) = &self.moon_bindings {
                moon.bind(pass, uploads);
                work.resource_bind_calls += 1;
            } else if let Some(sky) = &self.sky_bindings {
                sky.bind(pass, uploads);
                work.resource_bind_calls += 1;
            }
        }
        pass.draw(if depth_test { 3..6 } else { 0..3 }, 0..1);
        work.pipeline_bind_calls += 1;
        work.fullscreen();
        work
    }
}
