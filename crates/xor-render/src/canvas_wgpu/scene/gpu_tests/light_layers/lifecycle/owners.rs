//! 所有观察者克隆必须同步保留actual allocation lease，BG亦保留完整14输入票据。
use super::super::*;
use crate::canvas_wgpu::{
    resource_budget::ResourceLease, scene::visibility::lod::LodFrameBindings,
};
pub(super) type Owner = (wgpu::Buffer, ResourceLease);
pub(super) struct Owners {
    pub tables: [Owner; 4],
    pub light: Owner,
    pages: Vec<[Owner; 2]>,
    bounds: Owner,
    lod: [Owner; 11],
    groups: LodFrameBindings,
}
impl Owners {
    pub(super) fn new(renderer: &WgpuCanvasRenderer) -> Self {
        let input = &renderer.scene.instance_buffers;
        let buffers = input.storage_buffers().unwrap();
        let leases = input.storage_leases().unwrap();
        let lod = renderer.scene.lod.as_ref().unwrap();
        Self {
            tables: std::array::from_fn(|i| (buffers[i].clone(), leases[i].clone())),
            light: (
                renderer.scene.local_lighting.table.buffer.clone(),
                renderer.scene.local_lighting.table.lease.clone(),
            ),
            pages: renderer.scene.geometry_pages.test_pages(),
            bounds: (
                input.bounds_buffer().unwrap().clone(),
                input.bounds_lease().unwrap().clone(),
            ),
            lod: lod.test_allocation_owners(),
            groups: lod.test_frame_bindings().unwrap(),
        }
    }
    pub(super) fn assert_same(&self, renderer: &WgpuCanvasRenderer) {
        let current = Self::new(renderer);
        assert_eq!(self.pages.len(), current.pages.len());
        for (old, new) in self
            .tables
            .iter()
            .zip(&current.tables)
            .chain([
                (&self.light, &current.light),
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
            assert_eq!(old.0, new.0, "热层变化真实Buffer不换");
            assert!(old.1.same_allocation(&new.1), "同Buffer持原票据");
        }
        assert!(
            self.groups.test_same_groups(&current.groups),
            "14实际输入BG稳态复用"
        );
    }
}
pub(super) fn staging(
    context: &Arc<GpuContext>,
    encoder: &mut wgpu::CommandEncoder,
    buffer: &wgpu::Buffer,
) -> wgpu::Buffer {
    let target = context.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("E51 actual old-command bytes"),
        size: buffer.size(),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_buffer_to_buffer(buffer, 0, &target, 0, buffer.size());
    target
}
pub(super) fn mapped(context: &Arc<GpuContext>, buffer: &wgpu::Buffer, label: &str) -> Vec<u32> {
    let (tx, rx) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |value| tx.send(value).unwrap());
    context
        .device()
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
    let bytes = buffer.slice(..).get_mapped_range();
    let words = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect::<Vec<_>>();
    drop(bytes);
    buffer.unmap();
    super::super::super::image::save(label, "u32le", bytemuck::cast_slice(&words));
    words
}
