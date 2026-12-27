//! 正面绕序与单双面光栅变体；直接、可见列表和阴影使用同一状态合同。
use super::passes::shadow_pipeline;
mod surface;
pub(in crate::canvas_wgpu::scene) use surface::SurfacePipelines;
pub(super) use surface::{create_variant, RasterVariant};

/// 所有Main/AOV/透明都沿此单双面和手性顺序，不创建另一光栅枚举。
pub(in crate::canvas_wgpu::scene) fn slot(double_sided: bool, mirrored: bool) -> u8 {
    u8::from(double_sided) * 2 + u8::from(mirrored)
}

pub(in crate::canvas_wgpu::scene) fn primitive(
    double_sided: bool,
    mirrored: bool,
) -> wgpu::PrimitiveState {
    wgpu::PrimitiveState {
        front_face: if mirrored {
            wgpu::FrontFace::Cw
        } else {
            wgpu::FrontFace::Ccw
        },
        cull_mode: if double_sided {
            None
        } else {
            Some(wgpu::Face::Back)
        },
        ..Default::default()
    }
}

#[cfg_attr(test, derive(Clone))]
pub(in crate::canvas_wgpu::scene) struct ShadowPipelines([wgpu::RenderPipeline; 3]);

impl ShadowPipelines {
    pub(in crate::canvas_wgpu::scene) fn packed(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        bias: i32,
        visible: bool,
        cascades: bool,
    ) -> Self {
        Self(std::array::from_fn(|index| {
            shadow_pipeline(
                device,
                shader,
                layout,
                bias,
                "Xor packed wind caster",
                primitive(index == 2, index == 1),
                false,
                visible,
                cascades,
                true,
            )
        }))
    }
    pub(super) fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        bias: i32,
        masked: bool,
        cascades: bool,
    ) -> Self {
        Self::new_with_visibility(device, shader, layout, bias, masked, false, cascades)
    }

    pub(in crate::canvas_wgpu::scene) fn new_with_visibility(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        bias: i32,
        masked: bool,
        visible: bool,
        cascades: bool,
    ) -> Self {
        Self(std::array::from_fn(|index| {
            shadow_pipeline(
                device,
                shader,
                layout,
                bias,
                "Xor shadow raster variant",
                primitive(index == 2, index == 1),
                masked,
                visible,
                cascades,
                false,
            )
        }))
    }

    pub(in crate::canvas_wgpu::scene) fn get(
        &self,
        double_sided: bool,
        mirrored: bool,
    ) -> &wgpu::RenderPipeline {
        // 剪裁Fragment也不消费front_facing；禁剔除时两种手性共享同一变体。
        &self.0[if double_sided {
            2
        } else {
            usize::from(mirrored)
        }]
    }
}
