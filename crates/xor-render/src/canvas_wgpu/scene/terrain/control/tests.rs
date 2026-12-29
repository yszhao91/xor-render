//! 纯计划在任何GPU创建前冻结来源/未来Write，显式低容量整体退款。
use super::*;
use crate::canvas_wgpu::resource_budget::ResourceBudget;
use std::sync::Arc;
fn request() -> ControlRequest {
    let payload = Arc::new(
        xor_asset::TerrainControlPayload::from_rgba(2, 2, vec![0u8; 16].into(), Default::default())
            .unwrap(),
    );
    let asset =
        crate::production::RenderTerrainControlAsset::from_payload("c".into(), 1, payload.clone())
            .unwrap();
    ControlRequest {
        key: ControlSourceKey::from_asset(&asset),
        source: payload,
        previous: None,
        ready: None,
    }
}
#[test]
fn terrain_control_plan_counts_one_actual_source_and_refunds_joint_rejection() {
    let (budget, _) = ResourceBudget::with_initial(16, 0);
    let mut limits = wgpu::Limits {
        max_bindings_per_bind_group: 53,
        ..Default::default()
    };
    let a = request();
    let b = ControlRequest {
        key: a.key.clone(),
        source: a.source.clone(),
        previous: None,
        ready: None,
    };
    let plan = ControlPlan::plan(vec![a, b], &budget, &limits).unwrap();
    assert_eq!(budget.used_bytes(), 16);
    assert_eq!(plan.graph().len(), 1);
    let graph = combine(
        Arc::new(crate::production::MaterialGraphLayout::default()),
        plan.graph(),
    );
    assert_eq!(&*graph.texture_root_slots, &[0]);
    assert_eq!(&*graph.texture_upload_roots, &[0]);
    assert_eq!(&*graph.texture_allocation_ids, &[None]);
    assert_eq!(graph.textures[0].mip_count, 1);
    // 两行各256B是实际Copy跨度；原共享staging还预付行尾与起点对齐各255B。
    assert_eq!(plan.staging_bytes(), 512 + 255 + 255);
    drop(plan);
    assert_eq!(budget.used_bytes(), 0);
    let (small, _) = ResourceBudget::with_initial(15, 0);
    assert!(ControlPlan::plan(vec![request()], &small, &limits).is_err());
    assert_eq!(small.used_bytes(), 0);
    let mut bad = request();
    bad.key.digest[0] ^= 1;
    assert!(ControlPlan::plan(vec![bad], &budget, &limits).is_err());
    assert_eq!(budget.used_bytes(), 0);
    limits.max_bindings_per_bind_group = 52;
    assert!(ControlPlan::plan(vec![request()], &budget, &limits).is_err());
    assert_eq!(budget.used_bytes(), 0);
}
#[test]
fn terrain_control_graph_preserves_ordinary_physical_alias_and_copy_dependencies() {
    use crate::production::{
        MaterialGraphLayout, MaterialGraphTexture, MaterialGraphTextureFormat,
    };
    let texture = |key: &str| MaterialGraphTexture {
        key: key.into(),
        source_revision: 1,
        extent: [2, 2],
        first_source_mip: 0,
        mip_count: 1,
        format: MaterialGraphTextureFormat::Rgba8Unorm,
        derived_payload_digest: None,
    };
    let base = Arc::new(MaterialGraphLayout {
        textures: vec![texture("a"), texture("z")].into(),
        texture_root_slots: vec![0, 0].into(),
        texture_allocation_ids: vec![None, None].into(),
        texture_upload_roots: vec![0].into(),
        ..Default::default()
    });
    let control = ControlGraphEntry::planned(&request().key);
    let graph = combine(base, std::slice::from_ref(&control));
    let a = graph.textures.iter().position(|t| t.key == "a").unwrap();
    let z = graph.textures.iter().position(|t| t.key == "z").unwrap();
    let c = graph
        .textures
        .iter()
        .position(|t| t.key.contains("terrain_control:"))
        .unwrap();
    assert_eq!(graph.texture_root_slots[z], a as u32);
    assert_eq!(graph.texture_root_slots[c], c as u32);
    assert_eq!(graph.texture_upload_roots.len(), 2);
    assert!(graph.texture_upload_roots.contains(&(a as u32)));
    let removed = combine(graph, &[]);
    assert_eq!(removed.textures.len(), 2);
    assert_eq!(&*removed.texture_root_slots, &[0, 0]);
    assert_eq!(&*removed.texture_upload_roots, &[0]);
}

/// 同一编码器先构造旧图再局部编辑，取消原提交，只提交 journal 的重放并读回两个物理版本。
#[test]
#[ignore = "实际 GPU 控制页写时复制和重放"]
fn control_pages_replay_preserves_both_versions() {
    use crate::canvas_wgpu::{scene::gpu_tests::runtime_support::device, uploads::FrameUploadPool};
    let (device, queue) = device(false);
    assert_ne!(device.adapter_info().device_type, wgpu::DeviceType::Cpu);
    let (budget, _) = ResourceBudget::with_initial(65536, 0);
    let mut pool = FrameUploadPool::new(&device, 65536, 8);
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut uploads = pool.begin(&device).unwrap();
    let mut bytes = [21, 14, 0, 35].repeat(64 * 35);
    let mut owners = Vec::new();
    for revision in 1..=3 {
        if revision == 2 {
            bytes[9 * 256..9 * 256 + 4].copy_from_slice(&[0, 20, 20, 40]);
        }
        let source = Arc::new(
            xor_asset::TerrainControlPayload::from_rgba(
                64,
                35,
                bytes.clone().into(),
                Default::default(),
            )
            .unwrap(),
        );
        let asset = crate::production::RenderTerrainControlAsset::from_payload(
            "control".into(),
            revision,
            source.clone(),
        )
        .unwrap();
        let key = ControlSourceKey::from_asset(&asset);
        let request = ControlRequest {
            key: key.clone(),
            source,
            ready: None,
            previous: owners.last().cloned(),
        };
        let plan = ControlPlan::plan(vec![request], &budget, &device.limits()).unwrap();
        let rows = [35, 8, 0][revision as usize - 1];
        assert_eq!(
            plan.staging_bytes(),
            if rows == 0 { 0 } else { rows * 256 + 510 }
        );
        uploads.prepare(&device, plan.staging_bytes()).unwrap();
        let before = uploads.bytes;
        let owner = plan
            .commit(&device, &mut encoder, &mut uploads)
            .remove(&key)
            .unwrap();
        assert_eq!(uploads.bytes - before, rows * 256);
        if revision == 3 {
            assert_eq!(
                owner.lease.allocation_identity(),
                owners[1].lease.allocation_identity()
            );
            assert_eq!(budget.used_bytes(), 2 * 35 * 256);
        }
        owners.push(owner);
    }
    uploads.finish(&mut encoder);
    drop(uploads);
    let original = encoder.finish();
    let mut replay = pool.begin(&device).unwrap();
    assert_eq!(
        replay.pending_material_texture_replay_graph_writes().len(),
        2
    );
    let mut encoder = device.create_command_encoder(&Default::default());
    replay.replay_pending(&mut encoder);
    assert_eq!(replay.replayed_commands, 4);
    drop(original);
    let size = 256 * 35;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: size * 3,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    for (i, o) in owners.iter().enumerate() {
        encoder.copy_texture_to_buffer(
            o.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: size * i as u64,
                    bytes_per_row: Some(256),
                    rows_per_image: None,
                },
            },
            o.texture.size(),
        );
    }
    replay.finish(&mut encoder);
    let submission = queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    buffer.map_async(wgpu::MapMode::Read, .., move |result| {
        tx.send(result).unwrap();
    });
    let timeout = std::time::Duration::from_secs(10);
    device
        .poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(timeout),
        })
        .unwrap();
    rx.recv_timeout(timeout).unwrap().unwrap();
    let data = buffer.get_mapped_range(..);
    for (i, o) in owners.iter().enumerate() {
        assert_eq!(
            &data[i * size as usize..(i + 1) * size as usize],
            o.source.rgba()
        );
    }
}
