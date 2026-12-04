//! 仅派生矩阵/支持边界，保原ModelDynamicScene Arc来源；不持clip或时间权威。
use super::{
    budget::invalid,
    math::{self, Matrix},
};
use crate::{
    canvas_scene::CanvasAnimationPoseUpdate, canvas_wgpu::CanvasRenderError,
    production::RenderMeshAnimation,
};
use std::sync::Arc;
#[derive(Clone)]
pub(in crate::canvas_wgpu::scene) struct DerivedPose {
    pub source: Arc<xor_asset::ModelDynamicScene>,
    pub revision: u64,
    pub palette: Arc<[[[f32; 4]; 4]]>,
    pub skin_offsets: Arc<[u32]>,
    pub weight_offsets: Arc<[u32]>,
    pub morph_weights: Arc<[Vec<f32>]>,
}
impl DerivedPose {
    pub(super) fn bind(animation: &RenderMeshAnimation) -> Result<Self, CanvasRenderError> {
        let (globals, banks) = math::bind_pose(&animation.source)?;
        let weights = animation
            .source
            .nodes
            .iter()
            .map(|n| n.morph_weights.clone())
            .collect::<Vec<_>>();
        Self::prepare(animation.source.clone(), 0, &globals, &banks, &weights)
    }
    pub(super) fn update(
        update: &CanvasAnimationPoseUpdate<'_>,
    ) -> Result<Self, CanvasRenderError> {
        Self::prepare(
            update.source.clone(),
            update.pose_revision,
            update.global_transforms,
            update.skin_matrices,
            update.morph_weights,
        )
    }
    fn prepare(
        source: Arc<xor_asset::ModelDynamicScene>,
        revision: u64,
        globals: &[Matrix],
        banks: &[Vec<Matrix>],
        weights: &[Vec<f32>],
    ) -> Result<Self, CanvasRenderError> {
        super::morph::validate_weights(&source, weights)?;
        if globals.len() != source.nodes.len()
            || banks.len() != source.skins.len()
            || banks
                .iter()
                .zip(&source.skins)
                .any(|(b, s)| b.len() != s.joints.len())
        {
            return Err(invalid("姿态目录必须与同来源完整节点/joints一一对应"));
        }
        let count = banks
            .iter()
            .try_fold(globals.len(), |n, b| n.checked_add(b.len()))
            .ok_or_else(|| invalid("palette目录溢出"))?;
        let count = weights
            .iter()
            .try_fold(count, |n, w| n.checked_add(w.len().div_ceil(16)))
            .ok_or_else(|| invalid("morph palette容量溢出"))?;
        let scalar_count = count
            .checked_mul(16)
            .ok_or_else(|| invalid("palette标量地址溢出"))?;
        u32::try_from(scalar_count).map_err(|_| invalid("palette标量地址超出u32"))?;
        let mut palette = Vec::new();
        palette
            .try_reserve_exact(count)
            .map_err(|_| invalid("palette派生分配失败"))?;
        for matrix in globals {
            palette.push(math::narrow(*matrix)?);
        }
        let mut offsets = Vec::new();
        offsets
            .try_reserve_exact(banks.len())
            .map_err(|_| invalid("skin偏移分配失败"))?;
        for bank in banks {
            offsets.push(palette.len() as u32);
            for matrix in bank {
                palette.push(math::narrow(*matrix)?);
            }
        }
        let mut weight_offsets = Vec::new();
        weight_offsets
            .try_reserve_exact(weights.len())
            .map_err(|_| invalid("权重偏移目录分配失败"))?;
        for weights in weights {
            weight_offsets
                .push(u32::try_from(palette.len() * 16).map_err(|_| invalid("权重标量地址溢出"))?);
            for block in weights.chunks(16) {
                let mut matrix = [[0.; 4]; 4];
                for (result, value) in matrix.iter_mut().flatten().zip(block) {
                    *result = *value;
                }
                palette.push(matrix);
            }
        }
        Ok(Self {
            weight_offsets: weight_offsets.into(),
            morph_weights: weights.to_vec().into(),
            source,
            revision,
            palette: palette.into(),
            skin_offsets: offsets.into(),
        })
    }
}
