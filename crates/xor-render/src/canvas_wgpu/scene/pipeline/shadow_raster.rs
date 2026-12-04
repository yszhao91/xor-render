//! 私有Raster只读两个Uniform，不绑定正在写的Shadow数组。
use super::ScenePipelines;
use crate::canvas_wgpu::{
    scene::{
        shadow_cascades::{
            ShadowSliceKey,
            uniforms::{ShadowUniformBindingSnapshot, ShadowUniformRef},
        },
        shadow_families::ShadowFamilyState,
    },
    uploads::FrameUploads,
};
use std::{cell::RefCell, num::NonZeroU64};

#[cfg_attr(test, derive(Clone))]
pub(super) struct ShadowRasterBindings {
    device: wgpu::Device,
    layout: wgpu::BindGroupLayout,
    cached: RefCell<Option<CachedRaster>>,
}
#[cfg_attr(test, derive(Clone))]
struct CachedRaster {
    group: wgpu::BindGroup,
    csm: ShadowUniformBindingSnapshot,
    selector: ShadowUniformBindingSnapshot,
}
impl CachedRaster {
    fn matches(&self, csm: &ShadowUniformRef<'_>, selector: &ShadowUniformRef<'_>) -> bool {
        // 仅owner生成的同renderer资源域；不用Device公有Eq跨Instance证明身份。
        self.csm.buffer() == csm.buffer()
            && self.csm.lease().same_allocation(csm.lease())
            && self.selector.buffer() == selector.buffer()
            && self.selector.lease().same_allocation(selector.lease())
    }
}
impl ShadowRasterBindings {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let entries = [(7, 400), (8, 16)].map(|(binding, size)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: NonZeroU64::new(size),
            },
            count: None,
        });
        Self {
            device: device.clone(),
            layout: device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Xor CSM private raster uniforms"),
                entries: &entries,
            }),
            cached: RefCell::new(None),
        }
    }
    fn bind(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        state: &ShadowFamilyState,
        key: ShadowSliceKey,
        uploads: &mut FrameUploads<'_>,
    ) {
        let csm = state
            .csm_uniform_ref(key.family_slot)
            .expect("获准CSM真实行");
        let selector = state
            .selector_uniform_ref(key.cascade_index)
            .expect("获准级联selector行");
        let mut cached = self.cached.borrow_mut();
        if !cached.as_ref().is_some_and(|b| b.matches(&csm, &selector)) {
            let entries = [(7, csm.buffer(), 400), (8, selector.buffer(), 16)].map(
                |(binding, buffer, size)| wgpu::BindGroupEntry {
                    binding,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer,
                        offset: 0,
                        size: NonZeroU64::new(size),
                    }),
                },
            );
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Xor owned CSM raster binding"),
                layout: &self.layout,
                entries: &entries,
            });
            *cached = Some(CachedRaster {
                group,
                csm: csm.snapshot(),
                selector: selector.snapshot(),
            });
        }
        let binding = cached.as_ref().expect("实际Uniform绑定");
        binding.csm.retain_read(uploads);
        binding.selector.retain_read(uploads);
        pass.set_bind_group(
            2,
            &binding.group,
            &[csm.dynamic_offset(), selector.dynamic_offset()],
        );
    }
}
impl ScenePipelines {
    /// 观察真实生产BG，通过VS fetch回读Uniform；不改变Buffer复制权限。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_shadow_raster_binding(
        &self,
        state: &ShadowFamilyState,
        key: ShadowSliceKey,
    ) -> (
        wgpu::BindGroup,
        wgpu::BindGroupLayout,
        [u32; 2],
        Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
    ) {
        let raster = self.shadow_raster.as_ref().expect("实际CSM管线");
        let csm = state.csm_uniform_ref(key.family_slot).unwrap();
        let selector = state.selector_uniform_ref(key.cascade_index).unwrap();
        let cached = raster.cached.borrow();
        let cached = cached.as_ref().expect("真实Shadow pass已创建该BG");
        assert!(cached.matches(&csm, &selector));
        (
            cached.group.clone(),
            raster.layout.clone(),
            [csm.dynamic_offset(), selector.dynamic_offset()],
            vec![csm.lease().clone(), selector.lease().clone()],
        )
    }
    pub(in crate::canvas_wgpu::scene) fn shadow_raster_layout(
        &self,
    ) -> Option<&wgpu::BindGroupLayout> {
        self.shadow_raster.as_ref().map(|r| &r.layout)
    }
    pub(in crate::canvas_wgpu::scene) fn bind_shadow_slice(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        state: &ShadowFamilyState,
        key: ShadowSliceKey,
        uploads: &mut FrameUploads<'_>,
    ) {
        if let Some(raster) = &self.shadow_raster {
            raster.bind(pass, state, key, uploads);
        }
    }
}
pub(super) fn pipeline_layout(
    device: &wgpu::Device,
    uniform: &wgpu::BindGroupLayout,
    material: Option<&wgpu::BindGroupLayout>,
    raster: Option<&ShadowRasterBindings>,
) -> wgpu::PipelineLayout {
    let layouts = [Some(uniform), material, raster.map(|r| &r.layout)];
    // Single沿旧group长度，避免默认布局新增空洞或Uniform种子。
    let count = if raster.is_some() {
        3
    } else if material.is_some() {
        2
    } else {
        1
    };
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Xor shadow direct raster layout"),
        bind_group_layouts: &layouts[..count],
        immediate_size: 0,
    })
}
