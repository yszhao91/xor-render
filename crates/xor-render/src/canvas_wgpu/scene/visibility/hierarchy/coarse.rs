//! 只筛根AABB，未知/变化输入fail-open；view目录属于独立本帧GPU版本。
mod graph;
mod owner;
mod planning;
#[cfg(test)]
mod tests;
mod view_bounds;
pub(in crate::canvas_wgpu::scene::visibility) use owner::SpatialFrameOwner;
pub(in crate::canvas_wgpu) use planning::SpatialFramePlan;
