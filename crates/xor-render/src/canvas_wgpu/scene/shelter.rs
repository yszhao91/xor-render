//! 可选的世界局部天气遮蔽。原点和作者稳定时只比较共享身份，不分配、不上传。
use super::{ScenePipelines, SceneRenderer};
use crate::{
    canvas_scene::{CanvasSceneEnvironment, CanvasWeatherShelter, EnvironmentMode},
    canvas_wgpu::{resource_budget::ResourceLease, views::FrameViewsPlan, CanvasRenderError},
    canvas_world::CanvasWorldFrame,
};
use std::sync::Arc;
mod pack;
mod shader;
pub(super) use shader::{compose, layout_entry, supported};

#[cfg_attr(test, derive(Clone))]
pub(super) struct ShelterGpu {
    source: Arc<CanvasWeatherShelter>,
    frame: CanvasWorldFrame,
    pub(super) buffer: wgpu::Buffer,
    pub(super) lease: ResourceLease,
}
#[derive(Default)]
pub(in crate::canvas_wgpu) enum ShelterPlan {
    #[default]
    Reuse,
    Clear,
    Install {
        source: Arc<CanvasWeatherShelter>,
        frame: CanvasWorldFrame,
        words: Vec<u32>,
        lease: ResourceLease,
    },
}
impl ShelterPlan {
    pub(super) fn allocation(&self, pipelines: &ScenePipelines) -> Option<(u64, u64)> {
        let lease = match self {
            Self::Reuse => &pipelines.shelter.as_ref()?.lease,
            Self::Clear => return None,
            Self::Install { lease, .. } => lease,
        };
        Some((lease.id(), lease.bytes()))
    }
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_shelter(
        &self,
        device: &wgpu::Device,
        env: &CanvasSceneEnvironment,
        views: &FrameViewsPlan,
        frame: CanvasWorldFrame,
    ) -> Result<ShelterPlan, CanvasRenderError> {
        if !views.has_renderable_views() {
            return Ok(ShelterPlan::Reuse);
        }
        let active = env.mode != EnvironmentMode::Disabled
            && env.atmosphere.is_some()
            && views
                .views()
                .iter()
                .any(|v| v.profile != crate::canvas::RenderCanvasProfile::Cad);
        let installed = self.pipelines.shelter.as_ref();
        let Some(source) = env
            .weather_shelter
            .as_ref()
            .filter(|s| active && (s.surface_volume_count() > 0 || s.diffuse_transfer().is_some()))
        else {
            return Ok(if installed.is_some() {
                ShelterPlan::Clear
            } else {
                ShelterPlan::Reuse
            });
        };
        // 编辑器重投影会重建遮蔽体，但共享同一张静态传递表。仅在原点合同与
        // 全部作者数据不变时复用。异表直接走安装，避免让旧表常驻并反复全表比较。
        if installed.is_some_and(|old| {
            if old.frame != frame {
                return false;
            }
            if Arc::ptr_eq(&old.source, source) {
                return true;
            }
            let grids = old.source.diffuse_transfer().zip(source.diffuse_transfer());
            grids.is_some_and(|(a, b)| std::ptr::eq(a, b)) && old.source == *source
        }) {
            return Ok(ShelterPlan::Reuse);
        }
        let bytes = pack::bytes(source);
        let limits = device.limits();
        if !supported(&limits)
            || bytes > limits.max_storage_buffer_binding_size
            || bytes > limits.max_buffer_size
        {
            return Err(CanvasRenderError::InvalidEnvironment {
                reason: "显式天气遮蔽超出设备片元存储绑定或缓冲尺寸上限",
            });
        }
        let lease = super::environment::budget::admit(&self.environment.budget, &[bytes])?
            .pop()
            .expect("单个天气遮蔽资源");
        let words = pack::encode(source, frame)?;
        Ok(ShelterPlan::Install {
            source: source.clone(),
            frame,
            words,
            lease,
        })
    }
    pub(super) fn install_shelter(&mut self, device: &wgpu::Device, plan: ShelterPlan) {
        self.pipelines.shelter = match plan {
            ShelterPlan::Reuse => return,
            ShelterPlan::Clear => None,
            ShelterPlan::Install {
                source,
                frame,
                words,
                lease,
            } => {
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Xor weather shelter BVH"),
                    size: lease.bytes(),
                    usage: wgpu::BufferUsages::STORAGE,
                    mapped_at_creation: true,
                });
                buffer
                    .slice(..)
                    .get_mapped_range_mut()
                    .copy_from_slice(bytemuck::cast_slice(&words));
                buffer.unmap();
                Some(ShelterGpu {
                    source,
                    frame,
                    buffer,
                    lease,
                })
            }
        }
    }
}
