//! 观察者必须持真实Buffer+原lease；层变化只比较真实资源，不以CPU目录替代。
use super::*;
use crate::canvas_wgpu::scene::gpu_tests::instance_storage::META_BYTES;
use crate::canvas_wgpu::{
    resource_budget::ResourceLease, scene::visibility::VisibilityTestBuffers,
};

pub(super) struct Owners {
    pub tables: [(wgpu::Buffer, ResourceLease); 4],
    material: (wgpu::Buffer, ResourceLease),
    bounds: (wgpu::Buffer, ResourceLease),
    pages: Vec<[(wgpu::Buffer, ResourceLease); 2]>,
    visibility: Option<VisibilityTestBuffers>,
    lod: [(wgpu::Buffer, ResourceLease); 11],
}

impl Owners {
    pub fn new(renderer: &WgpuCanvasRenderer) -> Self {
        let instances = &renderer.scene.instance_buffers;
        let buffers = instances.storage_buffers().unwrap();
        let leases = instances.storage_leases().unwrap();
        Self {
            tables: std::array::from_fn(|i| (buffers[i].clone(), leases[i].clone())),
            material: (
                instances.material_buffer().unwrap().clone(),
                instances.material_lease().unwrap().clone(),
            ),
            bounds: (
                instances.bounds_buffer().unwrap().clone(),
                instances.bounds_lease().unwrap().clone(),
            ),
            pages: renderer.scene.geometry_pages.test_pages(),
            visibility: renderer
                .scene
                .visibility
                .as_ref()
                .and_then(|visibility| visibility.scene.as_ref())
                .map(|scene| scene.test_admission_buffers()),
            lod: renderer
                .scene
                .lod
                .as_ref()
                .unwrap()
                .test_allocation_owners(),
        }
    }
    pub fn assert_same(&self, renderer: &WgpuCanvasRenderer) {
        let current = Self::new(renderer);
        for (old, new) in self
            .tables
            .iter()
            .zip(&current.tables)
            .chain([
                (&self.material, &current.material),
                (&self.bounds, &current.bounds),
            ])
            .chain(self.lod.iter().zip(&current.lod))
            .chain(
                self.pages
                    .iter()
                    .flatten()
                    .zip(current.pages.iter().flatten()),
            )
        {
            assert_eq!(old.0, new.0, "层变化不能换真实Buffer");
            assert_eq!(old.1.id(), new.1.id(), "同Buffer继续使用原allocation票据");
        }
        assert_eq!(self.pages.len(), current.pages.len());
        assert_eq!(
            self.visibility, current.visibility,
            "层变化不能重建tree/visible/catalog/args"
        );
    }
}

pub(super) fn metadata(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) -> Vec<u32> {
    let tables = &renderer.scene.instance_buffers;
    let buffer = tables.storage_buffers().unwrap()[3];
    let raw = fixture::words(context, buffer, label);
    // 读回完整分配供旧命令逐字节比对。扩容尾部可能不足一行，也可能超过一行。
    assert_eq!(std::mem::size_of_val(raw.as_slice()) as u64, buffer.size());
    assert!(tables.lod_input_rows()[0].checked_mul(META_BYTES).unwrap() <= buffer.size());
    raw
}

pub(super) fn assert_layers_only(renderer: &WgpuCanvasRenderer) {
    let d = renderer.diagnostics();
    assert_eq!(
        d.uploaded_instance_bytes, META_BYTES,
        "仅一份实际对象Meta48"
    );
    assert_eq!(d.instance_records_updated, 1);
    assert_eq!(
        d.uploaded_vertex_bytes
            + d.uploaded_index_bytes
            + d.uploaded_bounds_bytes
            + d.uploaded_material_parameter_bytes,
        0
    );
    assert!(!d.scene_mesh_rebuilt);
    assert!(!d.scene_bounds_rebuilt);
    assert!(!d.spatial.tree_rebuilt);
    assert_eq!(d.spatial.uploaded_node_bytes, 0);
}

pub(super) fn state(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) -> (Vec<u32>, Vec<u32>, Vec<u32>, usize) {
    let lod = renderer.scene.lod.as_ref().unwrap();
    let selected = fixture::words(context, lod.test_outputs()[0], &format!("{label}-selected"));
    let history = fixture::words(context, lod.test_history(), &format!("{label}-history"));
    let (params, stride) = lod.test_history_params();
    (
        selected,
        history,
        fixture::words(context, params, &format!("{label}-params")),
        stride as usize / 4,
    )
}

pub(super) fn history_row<'a>(
    history: &'a [u32],
    params: &[u32],
    stride: usize,
    source_count: usize,
    draw: usize,
) -> &'a [u32] {
    assert!(params.len() >= stride);
    assert_eq!(params[55], 1);
    let slot = params[52] as usize;
    let first = (slot * source_count + draw) * 8;
    &history[first..first + 8]
}

pub(super) fn read_mapped(context: &Arc<GpuContext>, buffer: &wgpu::Buffer) -> Vec<u32> {
    let (tx, rx) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
    context
        .device()
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
    let mapped = buffer.slice(..).get_mapped_range();
    let result = mapped
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect();
    drop(mapped);
    buffer.unmap();
    result
}
