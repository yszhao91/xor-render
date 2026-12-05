//! 标准alpha覆盖的独立PSO；不复用写深度的不透明变体或无序间接实例。
use super::raster::{RasterVariant, create_variant};
use crate::canvas_scene::EnvironmentMode;

impl super::ScenePipelines {
    /// 只暂存实际需要的新变体；错误Scope获准前不改变当前生产程序。
    pub(in crate::canvas_wgpu::scene) fn stage_transparency(
        &self,
        device: &wgpu::Device,
        required: bool,
    ) -> Option<TransparentPipelines> {
        if !required || self.transparent.is_some() {
            return None;
        }
        let layout = super::bindings::layout(
            device,
            "Xor sorted alpha layout",
            &[
                &self.uniform_layout,
                &self.material_layout,
                &self.lighting_layout,
            ],
        );
        Some(TransparentPipelines::new(
            device,
            &self.shader,
            &layout,
            self.environment_flavor == super::EnvironmentPipelineFlavor::LegacyModes,
            self.surface_sample_count(),
        ))
    }

    /// 仅发布同次准备成功的独立候选，不克隆或重建整套ScenePipelines。
    pub(in crate::canvas_wgpu::scene) fn publish_transparency(
        &mut self,
        candidate: Option<TransparentPipelines>,
    ) {
        if let Some(candidate) = candidate {
            assert!(
                self.transparent.is_none(),
                "透明候选只能安装到未准备的程序槽"
            );
            self.transparent = Some(candidate);
        }
    }
}

#[cfg_attr(test, derive(Clone))]
pub(in crate::canvas_wgpu::scene) struct TransparentPipelines {
    primary: [Option<wgpu::RenderPipeline>; 4],
    disabled: Option<[Option<wgpu::RenderPipeline>; 4]>,
}

impl TransparentPipelines {
    pub(super) fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        legacy: bool,
        sample_count: u32,
    ) -> Self {
        Self::create_slots(device, shader, layout, 0b1111, legacy, sample_count)
    }

    /// 透明作者只准备该实际光栅槽；后增透明角色不重建已成功Direct句柄。
    pub(in crate::canvas_wgpu::scene) fn single(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        slot: u8,
        legacy: bool,
        sample_count: u32,
    ) -> Self {
        assert!(slot < 4, "透明光栅槽必须来自原有限目录");
        Self::create_slots(device, shader, layout, 1 << slot, legacy, sample_count)
    }

    fn create_slots(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        mask: u8,
        legacy: bool,
        sample_count: u32,
    ) -> Self {
        let create = |ambient| {
            std::array::from_fn(|index| {
                (mask & (1 << index) != 0).then(|| {
                    create_variant(
                        device,
                        shader,
                        layout,
                        RasterVariant {
                            index,
                            visible: false,
                            ambient,
                            transparent: true,
                            contour_mask: 0,
                            sample_count,
                        },
                    )
                })
            })
        };
        Self {
            primary: create(legacy.then_some(true)),
            disabled: legacy.then(|| create(Some(false))),
        }
    }

    pub(in crate::canvas_wgpu::scene) fn handles(&self) -> Vec<wgpu::RenderPipeline> {
        self.primary
            .iter()
            .chain(self.disabled.iter().flatten())
            .flatten()
            .cloned()
            .collect()
    }

    pub(in crate::canvas_wgpu::scene) fn get(
        &self,
        double_sided: bool,
        mirrored: bool,
        mode: EnvironmentMode,
    ) -> &wgpu::RenderPipeline {
        let variants = if mode == EnvironmentMode::Disabled {
            self.disabled.as_ref().unwrap_or(&self.primary)
        } else {
            &self.primary
        };
        variants[usize::from(super::raster::slot(double_sided, mirrored))]
            .as_ref()
            .expect("实际透明光栅槽必须先获同批准入")
    }
}
