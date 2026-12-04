//! Storage表装配入口；纯计划、实际上传、统计与脏区合并各有独立叶。
mod planning;
mod ranges;
mod stats;
mod storage;
#[cfg(test)]
mod tests;

#[cfg(test)]
use crate::canvas_wgpu::CanvasRenderError;
pub(super) use planning::checked_range_bytes;
pub(super) use planning::{TableBase, TablePlan, storage_limit};
pub(super) use ranges::ranges;
pub(in crate::canvas_wgpu::scene) use stats::TableUpload;
pub(super) use storage::{StorageTable, create_buffer};
