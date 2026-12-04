//! 同一真实Device的实际页owner/旧CommandBuffer/COW/恢复；不计时、不扩大旧回归。
use super::super::{GeometryPages, types::PlannedPage};
use crate::canvas_wgpu::{
    scene::{
        gpu_tests::{image, runtime_support::device},
        mesh::{GeometryCpuPage, SceneVertex},
        resources::SceneResourceBase,
    },
    uploads::FrameUploadPool,
};
use bytemuck::Zeroable;
use std::sync::Arc;

fn page(x: f32) -> GeometryCpuPage {
    let mut vertex = SceneVertex::zeroed();
    vertex.position[0] = x;
    GeometryCpuPage {
        source_vertices: None,
        vertices: vec![vertex; 3],
        indices: vec![0, 1, 2],
    }
}

fn settle(device: &wgpu::Device, pool: &mut FrameUploadPool) {
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(std::time::Duration::from_secs(30)),
        })
        .unwrap();
    drop(pool.begin(device).unwrap());
}

fn commit(
    pages: &mut GeometryPages,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pool: &mut FrameUploadPool,
    current: &[GeometryCpuPage],
    next: &[GeometryCpuPage],
) {
    let plan = pages
        .plan(&device.limits(), current, next, SceneResourceBase::Current)
        .unwrap();
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut uploads = pool.begin(device).unwrap();
    uploads.prepare(device, plan.staging_bytes()).unwrap();
    pages.commit(device, &mut encoder, &mut uploads, next, plan);
    uploads.finish(&mut encoder);
    drop(uploads);
    queue.submit([encoder.finish()]);
    settle(device, pool);
}

#[test]
#[ignore = "真实GPU：actual分页owner稳态复用/COW旧命令原payload/恢复同account及8B seed"]
fn actual_pages_reuse_cow_and_retired_commands_keep_original_bytes_and_charge() {
    let (device, queue) = device(false);
    let mut pages = GeometryPages::initial(&device, 2048);
    let budget = pages.budget().clone();
    let mut pool = FrameUploadPool::new(&device, 262144, 8);
    let current = [page(1.0), page(2.0)];
    commit(&mut pages, &device, &queue, &mut pool, &[], &current);
    assert_eq!(pages.memory().current_capacity_bytes, 408);
    assert_eq!(budget.used_bytes(), 408);
    let layout = pages.layout().clone();
    let mut observations = Vec::new();
    for round in 0..4 {
        let plan = pages
            .plan(
                &device.limits(),
                &current,
                &current,
                SceneResourceBase::Current,
            )
            .unwrap();
        assert_eq!(plan.staging_bytes(), 0);
        assert!(Arc::ptr_eq(plan.layout(), &layout));
        for (slot, entry) in plan.pages.iter().enumerate() {
            let PlannedPage::Reuse(owner) = entry else {
                panic!("稳定页不能创建新owner")
            };
            assert!(Arc::ptr_eq(owner, &pages.pages[slot]));
        }
        observations.push(serde_json::json!({"stage":"steady", "round":round,
            "actual_owner_reused":true,"layout_arc_reused":true,"staging_bytes":0,"live_bytes":budget.used_bytes()}));
    }
    let old = pages.test_pages();
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Xor old geometry page actual payload"),
        size: 204,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut read = pool.begin(&device).unwrap();
    for (buffer, lease) in &old[1] {
        read.retain_frame_resource(lease.clone());
        assert_eq!(buffer.size(), lease.bytes());
    }
    encoder.copy_buffer_to_buffer(&old[1][0].0, 0, &readback, 0, 192);
    encoder.copy_buffer_to_buffer(&old[1][1].0, 0, &readback, 192, 12);
    read.finish(&mut encoder);
    drop(read);
    let held = encoder.finish();
    let next = [page(1.0), page(4.0)];
    commit(&mut pages, &device, &queue, &mut pool, &current, &next);
    let actual = pages.test_pages();
    assert_eq!(old[0][0].0, actual[0][0].0);
    assert_ne!(old[1][0].0, actual[1][0].0);
    assert_ne!(old[1][1].0, actual[1][1].0);
    assert!(
        Arc::ptr_eq(pages.layout(), &layout),
        "相同描述的不同actual资源可复用Graph layout"
    );
    drop((old, actual));
    assert_eq!(budget.used_bytes(), 612, "未提交旧Read仍持原页两allocation");
    observations.push(serde_json::json!({"stage":"cow", "unchanged_slot_reused":true,
        "changed_slot_two_actual_buffers_replaced":true,"current_bytes":408,"old_command_live_bytes":budget.used_bytes()}));
    queue.submit([held]);
    let (tx, rx) = std::sync::mpsc::channel();
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
    settle(&device, &mut pool);
    rx.recv_timeout(std::time::Duration::from_secs(30))
        .unwrap()
        .unwrap();
    let mapped = readback.slice(..).get_mapped_range();
    let mut expected = bytemuck::cast_slice::<_, u8>(&current[1].vertices).to_vec();
    expected.extend_from_slice(bytemuck::cast_slice(&current[1].indices));
    let words = |bytes: &[u8]| {
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|row| u32::from_le_bytes(*row))
            .collect::<Vec<_>>()
    };
    image::save("geometry-page-retired-payload", "u32le", &mapped);
    image::save(
        "geometry-page-retired-payload",
        "json",
        &serde_json::to_vec_pretty(&serde_json::json!({
            "expected_words":words(&expected),"actual_words":words(&mapped),"old_bytes":204,
            "new_page_uploaded_before_old_command_submit":true,
        }))
        .unwrap(),
    );
    assert_eq!(&mapped[..], expected.as_slice());
    drop(mapped);
    readback.unmap();
    assert_eq!(budget.used_bytes(), 408);

    let old = pages.test_pages();
    let mut plan = pages
        .plan(
            &device.limits(),
            &next,
            &next,
            SceneResourceBase::AuthoritativeRebuild,
        )
        .unwrap();
    assert_eq!(budget.used_bytes(), 824, "旧408B+新408B+同批准入8B恢复seed");
    pages = plan.create_recovery_pages(&device);
    let seeds = pages.test_leases();
    assert_eq!(seeds[0].each_ref().map(|lease| lease.bytes()), [4, 4]);
    drop(seeds);
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut uploads = pool.begin(&device).unwrap();
    uploads.prepare(&device, plan.staging_bytes()).unwrap();
    let stats = pages.commit(&device, &mut encoder, &mut uploads, &next, plan);
    assert_eq!(stats.vertex_bytes, 384);
    assert_eq!(stats.index_bytes, 24);
    uploads.finish(&mut encoder);
    drop(uploads);
    assert_eq!(budget.used_bytes(), 816, "恢复seed没有读者，实际交换后释放");
    drop(old);
    queue.submit([encoder.finish()]);
    settle(&device, &mut pool);
    assert_eq!(budget.used_bytes(), 408);
    observations.push(serde_json::json!({"stage":"authoritative_recovery", "same_account":true,
        "joint_peak_bytes":824,"current_bytes":pages.memory().current_capacity_bytes,"live_bytes":budget.used_bytes()}));
    image::save(
        "geometry-page-owner-observations",
        "json",
        &serde_json::to_vec_pretty(&observations).unwrap(),
    );
}
