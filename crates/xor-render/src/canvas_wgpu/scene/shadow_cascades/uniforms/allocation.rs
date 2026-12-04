//! GPU创建只消费同次target票据；selector mapped冷写，不伪报逐帧Copy。
use super::{ShadowUniformKind, ShadowUniformPlan, ShadowUniforms};
use crate::canvas_wgpu::scene::shadow_cascades::ShadowSliceSelector;

impl ShadowUniformPlan {
    pub(in crate::canvas_wgpu::scene) fn create(self, device: &wgpu::Device) -> ShadowUniforms {
        match self {
            Self::Reuse(owner) => owner,
            Self::Create { layout, lease } => {
                assert_eq!(layout.bytes, lease.bytes(), "同次descriptor/lease不可错配");
                let selector = layout.kind == ShadowUniformKind::Selector;
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(if selector {
                        "Xor owned CSM slice selectors"
                    } else {
                        "Xor owned per-family CSM400 uniforms"
                    }),
                    size: layout.bytes,
                    usage: if selector {
                        wgpu::BufferUsages::UNIFORM
                    } else {
                        wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST
                    },
                    mapped_at_creation: selector,
                });
                if selector {
                    let mut mapped = buffer.slice(..).get_mapped_range_mut();
                    mapped.slice(..).fill(0);
                    for row in 0..layout.rows {
                        let selector = ShadowSliceSelector {
                            counts: [row, 0, 0, 0],
                        };
                        let offset = layout.offset(row) as usize;
                        mapped
                            .slice(offset..offset + 16)
                            .copy_from_slice(bytemuck::bytes_of(&selector));
                    }
                    drop(mapped);
                    buffer.unmap();
                }
                ShadowUniforms {
                    buffer,
                    layout,
                    lease,
                }
            }
        }
    }
}
