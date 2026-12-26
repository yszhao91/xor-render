//! 编码帧拥有独立暂存区；按提交完成映射回调复用，不在 render 返回时提前 recall。

mod author_program;
use author_program::RetainedAuthorProgram;
mod deferred;
mod environment_copy;
mod frame;
mod lease_set;
mod lightmap;
mod lightmap_graph;
mod material_texture;
mod material_texture_graph;
mod named_parameters;
pub(in crate::canvas_wgpu) use lightmap_graph::LightmapReplayWrite;
mod reflection_probe_graph;
pub(in crate::canvas_wgpu) use material_texture_graph::MaterialTextureReplayWrite;
pub(in crate::canvas_wgpu) use reflection_probe_graph::ReflectionProbeReplayWrite;
mod pool;
mod reservation;
mod retirement;
mod scatter;
mod selection;
mod status;
mod submission;
pub(super) use submission::UploadTicket;
mod texture;
mod texture_blocks;
mod texture_copy;
mod texture_rgba16f;
mod texture_rgba32f;
mod texture_rows;
use super::resource_budget::ResourceLease;
pub(in crate::canvas_wgpu) use deferred::{DeferredStaging, DeferredStagingPlan};
pub(in crate::canvas_wgpu) use environment_copy::{
    CopyDomain, CopyFragmentReceipt, EnvironmentReplaySnapshot, EnvironmentSourceRows,
    ReplayableCopyReceipt,
};
use lease_set::{FrameLeaseSet, LeaseIndexCache};
use scatter::{PatchChunk, RetiredPatch, ScatterCommand, ScatterEngine};
use texture::TextureCopy;
pub(in crate::canvas_wgpu) use texture_blocks::TextureBlockLayout;

use std::sync::{
    atomic::{AtomicU64, AtomicU8, Ordering},
    mpsc, Arc,
};
use web_time::Instant;
// 启用空间AA时每视口独立Post参数，计入最坏256B对齐；关闭仍只写原48B。
pub(super) const FRAME_UNIFORM_RESERVE: u64 = 16 * (768 + 256) + 256;

pub(super) struct FrameUploadPool {
    // Scatter 绑定按帧创建；设备句柄仅用于绑定装配，不持有预算资源版本。
    device: wgpu::Device,
    free: Vec<Chunk>,
    sender: mpsc::Sender<Chunk>,
    receiver: mpsc::Receiver<Chunk>,
    reserved: Arc<AtomicU64>,
    limit: u64,
    max_chunk: u64,
    pending: Vec<PendingUploads>,
    max_pending_frames: u32,
    rebuild_required: bool,
    scatter: Option<ScatterEngine>,
    free_patch: Vec<PatchChunk>,
    patch_sender: mpsc::Sender<PatchChunk>,
    patch_receiver: mpsc::Receiver<PatchChunk>,
    // 仅复用空的 CPU 索引容量，不保留资源身份或预算凭证。
    lease_index_cache: Option<LeaseIndexCache>,
}

struct Chunk {
    buffer: wgpu::Buffer,
    capacity: u64,
    reserved: Arc<AtomicU64>,
    idle_since: Instant,
}

impl Drop for Chunk {
    fn drop(&mut self) {
        self.reserved.fetch_sub(self.capacity, Ordering::Relaxed);
    }
}

pub(super) struct FrameUploads<'a> {
    pool: &'a mut FrameUploadPool,
    tracked: Option<(UploadTicket, usize)>,
    tail_reserve: u64,
    chunks: Vec<(Chunk, u64)>,
    pub(super) bytes: u64,
    pub(super) copy_commands: u32,
    transfers: Vec<UploadTransfer>,
    leases: FrameLeaseSet,
    environment_programs: Vec<Arc<crate::canvas_wgpu::scene::CookPipelines>>,
    author_programs: Vec<RetainedAuthorProgram>,
    patch: Option<(PatchChunk, u64)>,
    pub(super) scatter_dispatches: u32,
    pub(super) scatter_written_bytes: u64,
    pub(super) replayed_scatter_dispatches: u32,
    dependencies: Vec<Arc<EncodedUploads>>,
    pub(super) replayed_bytes: u64,
    pub(super) replayed_commands: u32,
    pub(super) scene_rebuild_required: bool,
}

/// 不复制 CPU 场景镜像；日志只保留既有 GPU 暂存和资源句柄。
struct BufferCopy {
    named_parameters: bool,
    target_lease: Option<ResourceLease>,
    source: wgpu::Buffer,
    source_offset: u64,
    target: wgpu::Buffer,
    target_offset: u64,
    size: u64,
    receipt: Option<CopyFragmentReceipt>,
}

enum UploadTransfer {
    Copy(BufferCopy),
    Scatter(ScatterCommand),
    Texture(TextureCopy),
}

struct RetiredChunk {
    chunk: Option<Chunk>,
    sender: mpsc::Sender<Chunk>,
}

struct EncodedUploads {
    // 0：编码/在途；1：GPU 完成；2：命令丢弃。
    state: AtomicU8,
    transfers: Vec<UploadTransfer>,
    _resource_leases: Vec<ResourceLease>,
    _chunks: Vec<RetiredChunk>,
    _patch: Option<RetiredPatch>,
}

/// 日志和原帧保留附件读者；重放仅持实际复制依赖，不能继承旧帧的附件读者。
struct PendingUploads {
    submission: Option<UploadTicket>,
    _environment_programs: Arc<Vec<Arc<crate::canvas_wgpu::scene::CookPipelines>>>,
    frame: Arc<EncodedUploads>,
    _read_resources: Arc<Vec<ResourceLease>>,
    _author_programs: Arc<Vec<RetainedAuthorProgram>>,
}

/// 每个后续帧保留其实际重放来源，直到该帧完成或被丢弃。
struct CompletionGuard {
    _environment_programs: Arc<Vec<Arc<crate::canvas_wgpu::scene::CookPipelines>>>,
    _author_programs: Arc<Vec<RetainedAuthorProgram>>,
    frame: Arc<EncodedUploads>,
    _dependencies: Vec<Arc<EncodedUploads>>,
    _read_resources: Arc<Vec<ResourceLease>>,
}
