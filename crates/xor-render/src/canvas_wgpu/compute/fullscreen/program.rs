use super::super::{layout, program, ComputeError as E};
use super::{
    owner::{GraphicsOwner, PreparedFullscreenProgram, PreparedGraphicsProgram},
    vertex, FullscreenProgramRequest, GraphicsProgramRequest,
};
use crate::canvas_wgpu::{scene::checked_program_creation_async, WgpuCanvasRenderer};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use web_time::Instant;
use xor_xsl::shader_module::{specialize_shader_stage, ShaderModuleStage};
pub(in crate::canvas_wgpu) mod common;
mod pipeline;
impl WgpuCanvasRenderer {
    /// 同Cook中分别选择真实VS/FS，经共享Core Stage与实际Device创建PSO。
    pub fn prepare_graphics_program(
        &mut self,
        source: &xor_asset::shader_module_asset::CookedShaderModule,
        r: &GraphicsProgramRequest,
        actual: &[super::super::ComputeBinding],
        resources: super::super::ShaderResourceInputs<'_>,
    ) -> Result<PreparedGraphicsProgram, E> {
        crate::canvas_wgpu::async_support::wait_native(
            self.prepare_graphics_program_async(source, r, actual, resources),
        )
    }

    /// 异步校验完成后才交付候选；浏览器必须使用本入口。
    pub async fn prepare_graphics_program_async(
        &mut self,
        source: &xor_asset::shader_module_asset::CookedShaderModule,
        r: &GraphicsProgramRequest,
        actual: &[super::super::ComputeBinding],
        resources: super::super::ShaderResourceInputs<'_>,
    ) -> Result<PreparedGraphicsProgram, E> {
        let context = self.gpu_context.as_ref().ok_or(E::ContextMismatch)?.clone();
        let mut core = common::compile(&context, source, r)?;
        let images = super::super::images::ImageShapes::new(resources, &context)?;
        layout::qualify_bindings(&mut core.bindings, &core.pairs, actual, resources, &images)?;
        common::finish(&mut self.scene, context, r, core).await
    }
    /// 旧Fullscreen合同只投影空VB布局/无depth；同一个prepare与原PSO计费核。
    pub fn prepare_fullscreen_program(
        &mut self,
        source: &xor_asset::shader_module_asset::CookedShaderModule,
        r: &FullscreenProgramRequest,
        actual: &[super::super::ComputeBinding],
        resources: super::super::ShaderResourceInputs<'_>,
    ) -> Result<PreparedFullscreenProgram, E> {
        crate::canvas_wgpu::async_support::wait_native(
            self.prepare_fullscreen_program_async(source, r, actual, resources),
        )
    }

    /// 异步校验完成后才交付候选；浏览器必须使用本入口。
    pub async fn prepare_fullscreen_program_async(
        &mut self,
        source: &xor_asset::shader_module_asset::CookedShaderModule,
        r: &FullscreenProgramRequest,
        actual: &[super::super::ComputeBinding],
        resources: super::super::ShaderResourceInputs<'_>,
    ) -> Result<PreparedFullscreenProgram, E> {
        self.prepare_graphics_program_async(
            source,
            &GraphicsProgramRequest {
                vertex_entry: r.vertex_entry.clone(),
                fragment_entry: r.fragment_entry.clone(),
                overrides: r.overrides.clone(),
                color_format: r.color_format,
                vertex_layouts: Vec::new(),
                depth: None,
            },
            actual,
            resources,
        )
        .await
    }
}
