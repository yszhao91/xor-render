//! 原四种Surface光栅槽的纯投影；不创建程序、预算或额外场景目录。
use crate::canvas_wgpu::scene::mesh::SceneMesh;

pub(super) const FULL: u8 = 0b1111;

/// 只借原future.mesh(current)的同版批次；未知来源/索引或动态actor保守取全槽。
/// 调用位置应是原cold遍历的同一条有效batch，不重算矩阵或猜测材质类别。
pub(in crate::canvas_wgpu::scene) fn from_batch(future: Option<&SceneMesh>, index: usize) -> u8 {
    let Some(future) = future else {
        return FULL;
    };
    let Some(batch) = future.batches.get(index) else {
        return FULL;
    };
    // skin/动态节点可改变最终手性；本片不建立actor->batch第二份资格或姿态缓存。
    if !future.skinning.actors.is_empty() {
        return FULL;
    }
    // 与原SurfacePipelines的四槽数据合同一致；双面仍必须区分front_facing手性。
    1 << crate::canvas_wgpu::scene::pipeline::raster::slot(batch.double_sided, batch.mirrored)
}

#[cfg(test)]
mod tests;
