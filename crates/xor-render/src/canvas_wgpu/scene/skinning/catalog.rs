//! 冷几何保留actor/source与真实global顶点范围；同网格不同actor绝不共享变形输出。
use super::{budget::invalid, pose::DerivedPose};
use crate::{
    canvas_wgpu::CanvasRenderError,
    production::{RenderMeshAnimation, RenderMeshAsset},
};
use std::{ops::Range, sync::Arc};
pub(in crate::canvas_wgpu::scene) struct ActorSource {
    pub object_id: Arc<str>,
    pub scene_index: usize,
    pub mesh_key: String,
    pub mesh_revision: u64,
    pub animation: Arc<RenderMeshAnimation>,
    pub vertices: Range<u32>,
    pub bind: Arc<DerivedPose>,
    /// 刚体rest支持box在冷装配计算一次；热帧只变换这些box和joint支持box。
    pub morph: super::morph::MorphSource,
    pub rigid_bounds: Vec<Option<xor_asset::ModelJointBounds>>,
}
#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct SkinningSources {
    pub actors: Vec<Arc<ActorSource>>,
    pub by_source: std::collections::HashMap<usize, usize>,
    pub by_id: std::collections::HashMap<Arc<str>, usize>,
    pub pages: Vec<Vec<super::page::PageInfluences>>,
    pub batches: Vec<Vec<(usize, usize)>>,
}
impl SkinningSources {
    pub(in crate::canvas_wgpu::scene) fn append(
        &mut self,
        mesh: &RenderMeshAsset,
        object_id: &str,
        scene_index: usize,
        first: u32,
        prepare_limit: u64,
    ) -> Result<(), CanvasRenderError> {
        let Some(animation) = mesh.animation.as_ref() else {
            return Ok(());
        };
        super::cold_budget::check_bind(&animation.source, prepare_limit)?;
        let end = first
            .checked_add(
                u32::try_from(mesh.vertices.len()).map_err(|_| invalid("动态源顶点超过u32"))?,
            )
            .ok_or_else(|| invalid("动态源顶点地址溢出"))?;
        let mut boxes = Vec::new();
        boxes
            .try_reserve_exact(animation.primitives.len())
            .map_err(|_| invalid("节点支持box分配失败"))?;
        for primitive in &animation.primitives {
            let last = primitive
                .vertex_start
                .checked_add(primitive.vertex_count)
                .ok_or_else(|| invalid("动态primitive范围溢出"))?;
            let vertices = mesh
                .vertices
                .get(primitive.vertex_start as usize..last as usize)
                .ok_or_else(|| invalid("动态primitive范围越界"))?;
            let mut lower = [f32::INFINITY; 3];
            let mut upper = [f32::NEG_INFINITY; 3];
            for vertex in vertices {
                for axis in 0..3 {
                    lower[axis] = lower[axis].min(vertex.position[axis]);
                    upper[axis] = upper[axis].max(vertex.position[axis]);
                }
            }
            boxes.push(
                (primitive.skin.is_none() && !vertices.is_empty()).then_some(
                    xor_asset::ModelJointBounds {
                        min: lower,
                        max: upper,
                    },
                ),
            );
        }
        let bind = if let Some(existing) = self
            .actors
            .iter()
            .find(|a| Arc::ptr_eq(&a.animation.source, &animation.source))
        {
            existing.bind.clone()
        } else {
            Arc::new(DerivedPose::bind(animation)?)
        };
        let retained = self
            .retained_actor_bytes()?
            .checked_add(super::cold_budget::pose_working_bytes(
                bind.palette.len() as u64,
                &bind.source,
            )?)
            .and_then(|n| {
                n.checked_add(
                    boxes.len() as u64
                        * core::mem::size_of::<Option<xor_asset::ModelJointBounds>>() as u64,
                )
            })
            .ok_or_else(|| invalid("morph联合冷准备容量溢出"))?;
        let available = prepare_limit
            .checked_sub(retained)
            .ok_or_else(|| invalid("morph联合冷准备超原额度"))?;
        let morph = super::morph::prepare(animation, &bind, available)?;
        self.by_source.insert(scene_index, self.actors.len());
        self.by_id.insert(Arc::from(object_id), self.actors.len());
        self.actors.push(Arc::new(ActorSource {
            object_id: Arc::from(object_id),
            scene_index,
            mesh_key: mesh.key.clone(),
            mesh_revision: mesh.revision,
            animation: animation.clone(),
            vertices: first..end,
            bind,
            rigid_bounds: boxes,
            morph,
        }));
        Ok(())
    }
}

impl SkinningSources {
    /// 节点负尺度的光栅剔除可独立变化，不允许跨动态base合成一次Count/Indirect状态。
    pub(in crate::canvas_wgpu::scene) fn is_dynamic_batch(&self, base: usize) -> bool {
        self.batches
            .iter()
            .any(|batches| batches.iter().any(|(b, _)| *b == base))
    }
}
