//! 冷森林成员索引：角色只派生到内部Meta，公共Instance的保留词仍为0。
use crate::canvas_scene::{CanvasHlodError, CanvasHlodSourceProof, CanvasSceneSnapshot};
use std::collections::HashMap;

pub(in crate::canvas_wgpu::scene) const PROXY: u32 = 1 << 31;
pub(in crate::canvas_wgpu::scene) struct HlodGroupMembers {
    pub(in crate::canvas_wgpu::scene) parent: Option<usize>,
    pub(in crate::canvas_wgpu::scene) proxy: Option<usize>,
    pub(in crate::canvas_wgpu::scene) sources: Vec<Option<usize>>,
    pub(in crate::canvas_wgpu::scene) children: Vec<usize>,
    pub(in crate::canvas_wgpu::scene) distance: f32,
    pub(in crate::canvas_wgpu::scene) expected: Option<CanvasHlodSourceProof>,
}
#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct HlodMembership {
    pub(in crate::canvas_wgpu::scene) groups: Vec<HlodGroupMembers>,
    roles: HashMap<String, u32>,
    directory: [u8; 32],
}
impl HlodMembership {
    pub(in crate::canvas_wgpu::scene) fn build(
        scene: &CanvasSceneSnapshot,
        limit: u64,
    ) -> Result<Self, CanvasHlodError> {
        crate::canvas_scene::validate_hlod_groups(scene)?;
        // 默认空森林不创建对象索引，也不改变原场景冷工作量。
        if scene.hlod_groups.is_empty() {
            return Ok(Self::default());
        }
        let refs = scene
            .hlod_groups
            .iter()
            .try_fold(0u64, |n, g| {
                let strings = g
                    .fine_objects
                    .iter()
                    .chain(&g.children)
                    .try_fold(g.id.len() as u64 + g.proxy_object.len() as u64, |n, s| {
                        n.checked_add(s.len() as u64)
                    })?;
                n.checked_add(
                    strings
                        .checked_mul(2)?
                        .checked_add((1 + g.fine_objects.len() + g.children.len()) as u64 * 128)?,
                )
            })
            .unwrap_or(u64::MAX);
        let required = refs.saturating_add(scene.objects.len() as u64 * 64);
        if required > limit {
            return Err(CanvasHlodError::CapacityExceeded {
                resource: "作者森林冷索引",
                required,
                limit,
            });
        }
        let mut objects = HashMap::new();
        objects
            .try_reserve(scene.objects.len())
            .map_err(|_| CanvasHlodError::AllocationFailed("对象成员索引"))?;
        for (index, object) in scene.objects.iter().enumerate() {
            objects.insert(object.id.as_str(), index);
        }
        let mut groups = HashMap::new();
        groups
            .try_reserve(scene.hlod_groups.len())
            .map_err(|_| CanvasHlodError::AllocationFailed("组成员索引"))?;
        for (index, group) in scene.hlod_groups.iter().enumerate() {
            groups.insert(group.id.as_str(), index);
        }
        let total = scene
            .hlod_groups
            .iter()
            .map(|g| 1 + g.fine_objects.len())
            .sum();
        let mut result = Self {
            directory: crate::production::hlod::directory_digest(scene, limit)?,
            ..Self::default()
        };
        result
            .roles
            .try_reserve(total)
            .map_err(|_| CanvasHlodError::AllocationFailed("内部角色索引"))?;
        result
            .groups
            .try_reserve_exact(groups.len())
            .map_err(|_| CanvasHlodError::AllocationFailed("内部组目录"))?;
        for (index, group) in scene.hlod_groups.iter().enumerate() {
            result
                .roles
                .insert(group.proxy_object.clone(), PROXY | (index + 1) as u32);
            let mut sources = Vec::new();
            sources
                .try_reserve_exact(group.fine_objects.len())
                .map_err(|_| CanvasHlodError::AllocationFailed("细节成员索引"))?;
            for id in &group.fine_objects {
                result.roles.insert(id.clone(), (index + 1) as u32);
                sources.push(objects.get(id.as_str()).copied());
            }
            let mut children = Vec::new();
            children
                .try_reserve_exact(group.children.len())
                .map_err(|_| CanvasHlodError::AllocationFailed("子组目录"))?;
            children.extend(group.children.iter().map(|id| groups[id.as_str()]));
            result.groups.push(HlodGroupMembers {
                parent: None,
                proxy: objects.get(group.proxy_object.as_str()).copied(),
                sources,
                children,
                distance: group.switch_distance,
                expected: group.source_proof,
            });
        }
        for group in 0..result.groups.len() {
            for slot in 0..result.groups[group].children.len() {
                let child = result.groups[group].children[slot];
                result.groups[child].parent = Some(group);
            }
        }
        Ok(result)
    }
    pub(in crate::canvas_wgpu::scene) fn matches(
        &self,
        scene: &CanvasSceneSnapshot,
        limit: u64,
    ) -> Result<bool, CanvasHlodError> {
        if scene.hlod_groups.is_empty() {
            return Ok(self.groups.is_empty());
        }
        Ok(self.directory == crate::production::hlod::directory_digest(scene, limit)?)
    }
    pub(in crate::canvas_wgpu::scene) fn role(&self, id: &str) -> u32 {
        self.roles.get(id).copied().unwrap_or(0)
    }
    pub(in crate::canvas_wgpu::scene) fn is_proxy(&self, id: &str) -> bool {
        self.role(id) & PROXY != 0
    }
}
