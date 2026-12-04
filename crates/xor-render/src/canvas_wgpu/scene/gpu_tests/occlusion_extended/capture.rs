//! 读全部真实字节再返回，不在首个数值断言前提前终止原件采集。
use super::*;

pub(super) struct ViewPixels {
    pub slot: u32,
    pub extent: [u32; 2],
    pub mips: Vec<[u32; 2]>,
    pub depth: Vec<u32>,
    pub levels: Vec<Vec<u32>>,
}
pub(super) struct Capture {
    pub work: encoding::Work,
    pub views: Vec<ViewPixels>,
    /// candidates/bins/selected/args/draw bases/counts：均为实际Buffer全容量。
    pub catalog: Option<[Vec<u32>; 6]>,
    /// transforms/appearances/references/metadata/materials：不复制GPU句柄到结果。
    pub tables: [Vec<u32>; 5],
    /// VB/IB原用途不含COPY_SRC；这里只保留CPU源，不能标为GPU回读。
    pub cpu_vertices: Vec<u32>,
    pub cpu_indices: Vec<u32>,
    pub reference: Option<Vec<u32>>,
}

pub(super) fn capture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &WgpuCanvasRenderer,
    state: &OcclusionProducer,
    encoded: encoding::Encoded,
    extent: [u32; 2],
) -> Capture {
    let encoding::Encoded {
        encoder,
        reference,
        work,
    } = encoded;
    queue.submit([encoder.finish()]);
    readback::wait(device);
    let views = state
        .test_views()
        .into_iter()
        .map(|view| {
            // 配对Texture+Lease观察在全部实际readback完成后一起Drop，没有裸clone逃逸。
            let depth = readback::texture(device, queue, &view.depth.0, 0, view.extent);
            let levels = view
                .mips
                .iter()
                .enumerate()
                .map(|(level, &mip)| {
                    readback::texture(device, queue, &view.hzb.0, level as u32, mip)
                })
                .collect();
            ViewPixels {
                slot: view.slot,
                extent: view.extent,
                mips: view.mips,
                depth,
                levels,
            }
        })
        .collect();
    let catalog = state
        .test_catalog_buffers()
        .map(|pairs| std::array::from_fn(|i| buffer(device, queue, &pairs[i].0)));
    let scene = &renderer.scene;
    let storage = scene.instance_buffers.storage_buffers().unwrap();
    let table_buffers = [
        storage[0],
        storage[1],
        storage[2],
        storage[3],
        scene.instance_buffers.material_buffer().unwrap(),
    ];
    Capture {
        work,
        views,
        catalog,
        tables: table_buffers.map(|b| buffer(device, queue, b)),
        cpu_vertices: bytemuck::cast_slice(&scene.mesh.vertices).to_vec(),
        cpu_indices: scene.mesh.indices.clone(),
        reference: reference.map(|texture| readback::texture(device, queue, &texture, 0, extent)),
    }
}

pub(super) fn buffer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    buffer: &wgpu::Buffer,
) -> Vec<u32> {
    super::super::visibility::read_buffer(device, queue, buffer, 0, buffer.size())
}
