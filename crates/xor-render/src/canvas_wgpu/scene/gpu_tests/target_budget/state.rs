//! 拒绝前后的真实GPU四表逐字节与CPU身份对照，避免只比较buffer句柄。
use super::*;
use crate::canvas_wgpu::scene::instance_buffers::InstanceBuffers;

pub(super) fn identities(renderer: &WgpuCanvasRenderer) -> (bool, usize, Vec<[u32; 4]>) {
    let InstanceBuffers::SceneTables(tables) = &renderer.scene.instance_buffers else {
        panic!("附件原子性专项必须获准实际Storage四表路径")
    };
    (
        renderer.scene.instance_buffers.scope_reset_pending(),
        tables.test_object_count(),
        (0..renderer.scene.mesh.instances.len())
            .map(|draw| tables.test_reference(draw))
            .collect(),
    )
}

pub(super) fn gpu_tables(
    renderer: &WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<Vec<u8>> {
    let sources = renderer
        .scene
        .instance_buffers
        .storage_buffers()
        .expect("矩阵/材质/引用/metadata须来自生产Storage GPU四表");
    let mut encoder = device.create_command_encoder(&Default::default());
    let buffers = sources.map(|source| {
        let target = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("目标拒绝生产GPU四表回读"),
            size: source.size(),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_buffer_to_buffer(source, 0, &target, 0, source.size());
        target
    });
    let (tx, rx) = std::sync::mpsc::channel();
    for buffer in &buffers {
        let tx = tx.clone();
        encoder.map_buffer_on_submit(buffer, wgpu::MapMode::Read, .., move |value| {
            tx.send(value).unwrap();
        });
    }
    queue.submit([encoder.finish()]);
    super::support::wait(device);
    for _ in &buffers {
        rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
    }
    buffers
        .into_iter()
        .map(|buffer| {
            let bytes = buffer.slice(..).get_mapped_range().to_vec();
            buffer.unmap();
            bytes
        })
        .collect()
}
