//! 只在结构目录变更或首次请求身份时扫描String；稳态/合法实例Delta借当前目录。
use super::SourceIdentityBuffer;
use crate::canvas_scene::CanvasSceneSnapshot;
use crate::canvas_wgpu::{CanvasRenderError, scene::mesh::SceneMesh};
use std::{collections::BTreeMap, sync::Arc};

pub(in crate::canvas_wgpu::scene::surface_outputs) struct SourceIdentityPlan {
    pub(in crate::canvas_wgpu::scene::surface_outputs) tokens: Vec<u32>,
    pub(in crate::canvas_wgpu::scene::surface_outputs) lookup: Arc<[String]>,
    pub(in crate::canvas_wgpu::scene::surface_outputs) bytes: u64,
    pub(in crate::canvas_wgpu::scene::surface_outputs) storage: bool,
}
impl SourceIdentityPlan {
    pub(in crate::canvas_wgpu::scene::surface_outputs) fn new(
        limits: &wgpu::Limits,
        snapshot: &CanvasSceneSnapshot,
        mesh: &SceneMesh,
        storage: bool,
    ) -> Result<Self, CanvasRenderError> {
        let mut ids = BTreeMap::new();
        for object in &snapshot.objects {
            if object.id.is_empty() || ids.insert(object.id.as_str(), 0_u32).is_some() {
                return Err(CanvasRenderError::InvalidSceneInstance {
                    object_id: object.id.clone(),
                    reason: "共享对象身份要求真实作者id非空且唯一",
                });
            }
        }
        let mut lookup = vec![String::new()];
        for (id, token) in &mut ids {
            *token = u32::try_from(lookup.len())
                .map_err(|_| CanvasRenderError::FrameTargetCapacityOverflow)?;
            lookup.push((*id).to_owned());
        }
        let tokens = mesh
            .instance_objects
            .iter()
            .map(|source| match source {
                None => Ok(0),
                Some(id) => ids.get(id.as_str()).copied().ok_or_else(|| {
                    CanvasRenderError::InvalidSceneInstance {
                        object_id: id.clone(),
                        reason: "共享表面的绘制来源不在同版作者目录中",
                    }
                }),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let bytes = u64::try_from(tokens.len().max(1))
            .ok()
            .and_then(|n| n.checked_mul(4))
            .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)?;
        let max_bytes = if storage {
            limits
                .max_buffer_size
                .min(limits.max_storage_buffer_binding_size)
        } else {
            limits.max_buffer_size
        };
        if bytes > max_bytes {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "共享对象来源身份Buffer",
                required_bytes: bytes,
                max_bytes,
            });
        }
        Ok(Self {
            tokens,
            lookup: lookup.into(),
            bytes,
            storage,
        })
    }
    pub(in crate::canvas_wgpu::scene::surface_outputs) fn matches(
        &self,
        current: &SourceIdentityBuffer,
    ) -> bool {
        self.storage == current.storage
            && self.tokens[..] == *current.tokens
            && self.lookup == current.lookup
    }
}
