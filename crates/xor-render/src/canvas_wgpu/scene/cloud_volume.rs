//! 原场景照明预算与组0共用的只读32³体。按修订写一次，大量视口和材质共享一份。
use super::SceneRenderer;
use crate::canvas_scene::CanvasSceneEnvironment;
use crate::canvas_wgpu::{
    resource_budget::ResourceLease, views::FrameViewsPlan, CanvasRenderError,
};
use crate::production::RenderAssetSnapshot;
use std::sync::Arc;
mod graph;
pub(super) mod packing;
mod shader;
pub(super) use crate::production::CLOUD_FORMATION_BYTES as BYTES;
pub(in crate::canvas_wgpu::scene) use shader::{
    compose, layout_entry, solar_receiver, solar_supported, supported,
};
#[cfg_attr(test, derive(Clone))]
pub(in crate::canvas_wgpu::scene) struct CloudVolume {
    key: Arc<str>,
    pub(super) buffer: wgpu::Buffer,
    pub(super) lease: ResourceLease,
    // 同修订和同作者字节都要匹配，防同键重载产生陈旧云影。
    revision: u64,
    // 上次核验此键的纹理目录修订。即使无视图帧消耗了dirty位，仍然能发现待发布的更新。
    catalog_revision: u64,
    source: Arc<[u8]>,
}
#[derive(Default)]
pub(in crate::canvas_wgpu) enum CloudPlan {
    #[default]
    Reuse,
    Clear,
    Install {
        key: Arc<str>,
        revision: u64,
        catalog_revision: u64,
        source: Arc<[u8]>,
        lease: ResourceLease,
    },
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_cloud_volume(
        &mut self,
        device: &wgpu::Device,
        env: &CanvasSceneEnvironment,
        assets: &RenderAssetSnapshot,
        views: &FrameViewsPlan,
        catalog_revision: u64,
    ) -> Result<CloudPlan, CanvasRenderError> {
        if !views.has_renderable_views() {
            return Ok(CloudPlan::Reuse);
        }
        let installed = self.pipelines.cloud_volume.as_mut();
        let key = env.active_cloud_formation_texture();
        let active = views
            .views()
            .iter()
            .any(|v| v.profile != crate::canvas::RenderCanvasProfile::Cad);
        if key.is_none() || !active {
            return Ok(if installed.is_some() {
                CloudPlan::Clear
            } else {
                CloudPlan::Reuse
            });
        }
        let key = key.expect("已验证显式云形");
        if !supported(&device.limits()) {
            return Err(CanvasRenderError::InvalidEnvironment {
                reason: "显式32³云形需要支持组0附加的片元只读存储和128KiB绑定",
            });
        }
        if installed
            .as_deref()
            .is_some_and(|v| v.key.as_ref() == key && v.catalog_revision == catalog_revision)
        {
            return Ok(CloudPlan::Reuse);
        }
        let texture = assets
            .texture(key)
            .ok_or(CanvasRenderError::InvalidEnvironment {
                reason: "缺少显式云形纹理",
            })?;
        let source = &assets
            .cloud_formation_mip(key)
            .map_err(|reason| CanvasRenderError::InvalidEnvironment { reason })?
            .rgba8;
        if let Some(v) = installed.filter(|v| {
            v.key.as_ref() == key
                && v.revision == texture.revision
                && Arc::ptr_eq(&v.source, source)
        }) {
            // 目录中别的资产变化，当前体的已收费分配与在途读者可安全复用。
            v.catalog_revision = catalog_revision;
            return Ok(CloudPlan::Reuse);
        }
        let lease = super::environment::budget::admit(&self.environment.budget, &[BYTES])?
            .pop()
            .expect("单个不可变体素资源");
        Ok(CloudPlan::Install {
            key: env.cloud_formation_texture.as_ref().unwrap().clone(),
            revision: texture.revision,
            catalog_revision,
            source: source.clone(),
            lease,
        })
    }
    pub(in crate::canvas_wgpu) fn commit_weather_fields(
        &mut self,
        device: &wgpu::Device,
        cloud: CloudPlan,
        shelter: super::shelter::ShelterPlan,
    ) {
        if matches!(cloud, CloudPlan::Reuse)
            && matches!(shelter, super::shelter::ShelterPlan::Reuse)
        {
            return;
        }
        self.install_cloud_volume(device, cloud);
        self.install_shelter(device, shelter);
        self.uniform_bind_group = super::instance_binding::scene_bind_group(
            device,
            &self.pipelines,
            &self.view_uniforms,
            &self.instance_buffers,
        );
    }
    fn install_cloud_volume(&mut self, device: &wgpu::Device, plan: CloudPlan) {
        self.pipelines.cloud_volume = match plan {
            CloudPlan::Reuse => return,
            CloudPlan::Clear => None,
            CloudPlan::Install {
                key,
                revision,
                catalog_revision,
                source,
                lease,
            } => {
                // 直接填入已计费、尚未发布的不可变GPU目标。与帧encoder无依赖，丢帧后无需重放。
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Xor authored cloud RB X pairs"),
                    size: BYTES,
                    usage: wgpu::BufferUsages::STORAGE,
                    mapped_at_creation: true,
                });
                {
                    let mut mapped = buffer.slice(..).get_mapped_range_mut();
                    packing::write_pairs(&source, |offset, row| {
                        mapped
                            .slice(offset..offset + row.len())
                            .copy_from_slice(row);
                    });
                }
                buffer.unmap();
                Some(CloudVolume {
                    key,
                    revision,
                    catalog_revision,
                    source,
                    buffer,
                    lease,
                })
            }
        };
    }
}
