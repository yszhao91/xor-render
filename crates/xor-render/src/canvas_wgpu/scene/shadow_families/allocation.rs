//! 不可失败的GPU创建只消费纯计划票据；descriptor改变整张COW。
use super::{
    ShadowFamiliesPlan, ShadowFamilyState,
    planning::PlannedResource,
    types::{ActiveFamily, ShadowAllocation},
};
use std::sync::Arc;

impl ShadowFamilyState {
    pub(in crate::canvas_wgpu) fn commit(
        &mut self,
        device: &wgpu::Device,
        mut plan: ShadowFamiliesPlan,
    ) {
        if !plan.active {
            return;
        }
        let mut families = Vec::with_capacity(plan.families.len());
        for (layout, family) in plan.layouts.iter().zip(std::mem::take(&mut plan.families)) {
            let owner = match family.resource {
                PlannedResource::Reuse(owner) => owner,
                PlannedResource::Create(lease) => {
                    let texture = device.create_texture(&wgpu::TextureDescriptor {
                        label: Some("Xor independent directional shadow family"),
                        size: wgpu::Extent3d {
                            width: layout.resolution,
                            height: layout.resolution,
                            depth_or_array_layers: layout.cascade_count,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Depth32Float,
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                            | wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    });
                    let (view, layer_views) = if layout.cascade_count == 1 {
                        (
                            texture.create_view(&wgpu::TextureViewDescriptor::default()),
                            Vec::new(),
                        )
                    } else {
                        let view = texture.create_view(&wgpu::TextureViewDescriptor {
                            dimension: Some(wgpu::TextureViewDimension::D2Array),
                            array_layer_count: Some(layout.cascade_count),
                            mip_level_count: Some(1),
                            ..Default::default()
                        });
                        let layers = (0..layout.cascade_count)
                            .map(|index| {
                                texture.create_view(&wgpu::TextureViewDescriptor {
                                    dimension: Some(wgpu::TextureViewDimension::D2),
                                    base_array_layer: index,
                                    array_layer_count: Some(1),
                                    mip_level_count: Some(1),
                                    ..Default::default()
                                })
                            })
                            .collect();
                        (view, layers)
                    };
                    Arc::new(ShadowAllocation {
                        view,
                        layer_views,
                        _texture: texture,
                        lease,
                    })
                }
            };
            families.push(ActiveFamily {
                owner,
                representative_view: family.representative_view,
            });
        }
        let uniforms = plan
            .uniforms
            .take()
            .map(|plans| plans.map(|plan| plan.create(device)));
        self.uniforms = uniforms;
        self.install(plan, families);
    }
}
