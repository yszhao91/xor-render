//! 已完成生产上传后的GPU真实行仪表；不是未实现的Blend产品入口或CPU模拟筛选。
use super::*;
use crate::canvas_wgpu::uploads::FrameUploadPool;

fn inject(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &WgpuCanvasRenderer,
) -> BTreeSet<String> {
    let scene = &renderer.scene;
    let storage = scene.instance_buffers.storage_buffers().unwrap();
    let material = scene.instance_buffers.material_buffer().unwrap();
    let mut refs = capture::buffer(device, queue, storage[2]);
    let mut meta = capture::buffer(device, queue, storage[3]);
    let mut mats = capture::buffer(device, queue, material);
    let mut rejected = BTreeSet::new();
    // 仪表步长借唯一生产ABI；只原identity/flags字段偏移保持不变。
    let reference_words = super::super::super::gpu_scene::TABLE_STRIDES[2] as usize / 4;
    let metadata_words = super::super::super::gpu_scene::TABLE_STRIDES[3] as usize / 4;
    let material_words = super::super::super::materials::MaterialParameters::WORDS;
    for index in 0..10 {
        let id = format!("cube-{index:03}");
        let draw = scene
            .mesh
            .instance_objects
            .iter()
            .position(|o| o.as_ref() == Some(&id))
            .unwrap();
        let offset = draw * reference_words;
        let identity = refs[offset] as usize * metadata_words;
        let mat = refs[offset + 3] as usize * material_words;
        match index {
            0 => refs[offset + 1] = refs[offset + 1].wrapping_add(1),
            1 => refs[offset + 2] = refs[offset + 2].wrapping_add(1),
            2 => meta[identity + 1] = 0,
            3 => meta[identity + 3] = 1 << 31,
            4 => refs[offset] = u32::MAX,
            5 => refs[offset + 3] = u32::MAX,
            6 => mats[mat + 15] = 0.5_f32.to_bits(),
            7 => mats[mat + 15] = (-2.0_f32).to_bits(),
            8 => meta[identity + 3] = 2,
            9 => meta[identity + 3] = 1,
            _ => unreachable!(),
        }
        // 008/009是合法selected/hovered，只影响Scene/CAD depth，不应从公共set移除。
        if index < 8 {
            rejected.insert(id);
        }
    }
    queue.write_buffer(storage[2], 0, bytemuck::cast_slice(&refs));
    queue.write_buffer(storage[3], 0, bytemuck::cast_slice(&meta));
    queue.write_buffer(material, 0, bytemuck::cast_slice(&mats));
    rejected
}

#[test]
#[ignore = "真实GPU：非法身份/未知交互位/索引/Mask/Blend拒绝，合法selected/hovered保留公共set"]
fn actual_gpu_identity_and_material_rows_reject_instrumented_sources() {
    let (device, queue) = device(false);
    let extent = [64, 64];
    let views = fixture::views(extent);
    let snapshot = fixture::cubes(193);
    let renderer = preparation::prepare(
        &device,
        &queue,
        &snapshot,
        &Default::default(),
        extent,
        &views,
        CanvasGizmoMode::Hidden,
    );
    let mut state = encoding::producer(&device, &renderer, extent, &views);
    let rejected = inject(&device, &queue, &renderer);
    let mut pool = FrameUploadPool::new(&device, 65536, 16);
    let encoded = encoding::record(
        &device, &renderer, &mut state, &mut pool, extent, &views, false,
    );
    let result = capture::capture(&device, &queue, &renderer, &state, encoded, extent);
    evidence::save(
        "gpu-row-corruption",
        &device,
        &renderer,
        &snapshot,
        &views,
        &result,
        &rejected,
        "000 generation;001 scope;002 alive;003 unknown interaction;004 object index;005 material index;006 mask flag;007 Blend flag instrument only;008 selected accepted;009 hovered accepted",
    );
    assert_eq!(rejected.len(), 8);
    oracle::selection(&result, &renderer, &snapshot, &rejected);
    oracle::views(&result, &views, false);
}
