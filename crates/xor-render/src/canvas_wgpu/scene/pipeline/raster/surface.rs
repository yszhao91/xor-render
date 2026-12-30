//! 原四槽Surface所有者；按需与eager共用单槽工厂，不在RenderPass创建。
use super::primitive;
mod joined;

#[cfg_attr(test, derive(Clone))]
pub(in crate::canvas_wgpu::scene) struct SurfacePipelines {
    primary: [Option<wgpu::RenderPipeline>; 4],
    disabled: Option<[Option<wgpu::RenderPipeline>; 4]>,
}

impl SurfacePipelines {
    pub(in crate::canvas_wgpu::scene) fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        visible: bool,
        legacy: bool,
        sample_count: u32,
    ) -> Self {
        Self::create_slots(
            device,
            shader,
            layout,
            0b1111,
            visible,
            legacy,
            sample_count,
            0,
            false,
        )
    }

    pub(in crate::canvas_wgpu::scene) fn has_slot(&self, slot: u8) -> bool {
        self.primary[usize::from(slot)].is_some()
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "沿用同一布局与受预算约束的槽掩码"
    )]
    pub(in crate::canvas_wgpu::scene::pipeline) fn for_layer(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        visible: bool,
        legacy: bool,
        sample_count: u32,
        basic: bool,
        mask: u8,
    ) -> Self {
        Self::create_slots(
            device,
            shader,
            layout,
            mask,
            visible,
            legacy,
            sample_count,
            0,
            basic,
        )
    }

    /// 构造仅保留原有限槽容器；没有工厂调用，也不伪造句柄。
    pub(in crate::canvas_wgpu::scene) fn empty(legacy: bool) -> Self {
        Self {
            primary: std::array::from_fn(|_| None),
            disabled: legacy.then(|| std::array::from_fn(|_| None)),
        }
    }

    /// Legacy两个ambient槽组须同时存在才算该手性已准备。
    pub(in crate::canvas_wgpu::scene) fn prepared_mask(&self) -> u8 {
        (0..4).fold(0, |mask, index| {
            mask | if self.primary[index].is_some()
                && self.disabled.as_ref().is_none_or(|v| v[index].is_some())
            {
                1 << index
            } else {
                0
            }
        })
    }

    /// 仅创建已获同一ProgramBudget准入的缺槽；Shader/Layout/MSAA均借原Owner。
    pub(in crate::canvas_wgpu::scene) fn prepare_missing(
        &self,
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        mask: u8,
        visible: bool,
        sample_count: u32,
    ) -> Self {
        self.prepare_missing_contours(device, shader, layout, mask, visible, sample_count, 0)
    }

    /// 同一原四槽工厂仅改变显示来源常量；数值准入/发布仍由原事务拥有。
    #[expect(
        clippy::too_many_arguments,
        reason = "共用槽工厂保留 VS 角色和轮廓来源常量"
    )]
    pub(in crate::canvas_wgpu::scene) fn prepare_missing_contours(
        &self,
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        mask: u8,
        visible: bool,
        sample_count: u32,
        contour_mask: u8,
    ) -> Self {
        assert_eq!(mask & !0b1111, 0);
        assert_eq!(mask & self.prepared_mask(), 0);
        Self::create_slots(
            device,
            shader,
            layout,
            mask,
            visible,
            self.disabled.is_some(),
            sample_count,
            contour_mask,
            false,
        )
    }

    /// 作者按实际槽与VS入口创建；其它有限槽保持None，不填重复或伪句柄。
    pub(in crate::canvas_wgpu::scene) fn single(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        slot: u8,
        visible: bool,
        legacy: bool,
        sample_count: u32,
    ) -> Self {
        assert!(slot < 4, "光栅槽必须来自原单双面/手性目录");
        Self::create_slots(
            device,
            shader,
            layout,
            1 << slot,
            visible,
            legacy,
            sample_count,
            0,
            false,
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "共用工厂分别接收光栅槽和轮廓边掩码"
    )]
    fn create_slots(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        mask: u8,
        visible: bool,
        legacy: bool,
        sample_count: u32,
        contour_mask: u8,
        basic: bool,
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
                            visible,
                            ambient,
                            transparent: false,
                            contour_mask,
                            basic,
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

    /// 只在最终身份成功后填旧None槽，不替换已编码Frame仍持有的旧句柄。
    pub(in crate::canvas_wgpu::scene) fn publish_missing(&mut self, candidate: Self) {
        assert_eq!(self.disabled.is_some(), candidate.disabled.is_some());
        let mask = candidate.prepared_mask();
        assert_eq!(mask & self.prepared_mask(), 0);
        for index in 0..4 {
            assert_eq!(candidate.primary[index].is_some(), mask & (1 << index) != 0);
            if let Some(disabled) = &candidate.disabled {
                assert_eq!(disabled[index].is_some(), mask & (1 << index) != 0);
            }
        }
        for (old, new) in self.primary.iter_mut().zip(candidate.primary) {
            if new.is_some() {
                *old = new;
            }
        }
        if let Some(new) = candidate.disabled {
            for (old, new) in self.disabled.as_mut().unwrap().iter_mut().zip(new) {
                if new.is_some() {
                    *old = new;
                }
            }
        }
    }

    /// 只克隆该工厂真实创建的句柄，用于原PSO数量票据保活。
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
        mode: crate::canvas_scene::EnvironmentMode,
    ) -> &wgpu::RenderPipeline {
        let variants = if mode == crate::canvas_scene::EnvironmentMode::Disabled {
            self.disabled.as_ref().unwrap_or(&self.primary)
        } else {
            &self.primary
        };
        variants[usize::from(super::slot(double_sided, mirrored))]
            .as_ref()
            .expect("实际Surface槽必须先在M1同批准入")
    }
}

/// 原场景光栅创建核的显式参数；透明/Visible只改变同一PSO描述，不建立第二工厂。
pub(in crate::canvas_wgpu::scene::pipeline) struct RasterVariant {
    pub index: usize,
    pub visible: bool,
    pub ambient: Option<bool>,
    pub transparent: bool,
    pub contour_mask: u8,
    pub basic: bool,
    pub sample_count: u32,
}

/// Main与透明都使用此单槽创建核；绕序和剔除仍由同一primitive合同生成。
pub(in crate::canvas_wgpu::scene::pipeline) fn create_variant(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    variant: RasterVariant,
) -> wgpu::RenderPipeline {
    super::super::passes::scene_pipeline(
        device,
        shader,
        layout,
        "Xor PBR raster variant",
        primitive(variant.index & 2 != 0, variant.index & 1 != 0),
        variant.visible,
        variant.ambient,
        variant.transparent,
        variant.sample_count,
        variant.contour_mask,
        variant.basic,
    )
}
