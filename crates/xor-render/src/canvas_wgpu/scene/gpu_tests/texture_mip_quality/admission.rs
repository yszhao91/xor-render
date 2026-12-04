//! 当前Legacy缓存与未来Some刻意不同；实际冷绑定必须用未来语义拒绝，不偷读旧None。
use super::{fixture as f, *};
use crate::canvas_wgpu::resource_budget::ResourceLease;
type BufferOwner = (wgpu::Buffer, ResourceLease);

pub(super) fn reject_future_data_colors(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    future_assets: &RenderAssetSnapshot,
) {
    let s = &renderer.scene;
    let accounts = ledgers::Ledgers::new(renderer);
    let before = accounts.used();
    let hard_limit = s.resident_texture_budget.limit_bytes();
    let old_buffers = buffers(renderer);
    let cache = s.materials.as_ref().unwrap();
    let groups = cache.test_bindings_with_resources();
    let textures = (0..5)
        .map(|slot| cache.test_asset_texture_with_resource(&golden::key(slot)))
        .collect::<Vec<_>>();
    for slot in ["base_color", "emissive"] {
        let mut invalid_scene = scene.clone();
        let uses = &mut invalid_scene.objects[0].material.inline_textures;
        if slot == "base_color" {
            uses.base_color = Some(golden::key(3));
        } else {
            uses.emissive = Some(golden::key(3));
        }
        // 原GPU cache是手写黄金None；未来实际decode有Some Data，所有字节/sRGB合法。
        let plan = s
            .plan_asset_upload(future_assets, context.device(), 65_536)
            .unwrap();
        let during = accounts.used();
        assert_eq!(
            plan.staging_bytes(),
            0,
            "元数据更新不能强迫相同完整字节再次上传"
        );
        assert_eq!(during, before, "冻结现有真实资源的别名不重复收费");
        let future_directory = plan.texture_graph_layout();
        let physical = plan.physical_graph_plan();
        assert_eq!(future_directory.len(), 5);
        assert_eq!(physical.root_allocation_ids.len(), 5);
        assert!(physical.new_upload_root_slots.is_empty());
        for (index, entry) in future_directory.iter().enumerate() {
            let source = future_assets
                .textures
                .iter()
                .find(|source| source.key == entry.key)
                .unwrap();
            assert_eq!(entry.key, golden::key(index));
            assert_eq!(
                source.mip_provenance,
                Some(TextureMipProvenance::v1(golden::recipe(index)).unwrap())
            );
            assert_eq!(entry.source_revision, source.revision);
            assert_eq!(entry.extent, [source.mips[0].width, source.mips[0].height]);
            assert_eq!(entry.mip_count as usize, source.mips.len());
            assert_eq!(
                physical.root_allocation_ids[index],
                Some(textures[index].1.id()),
                "未来逻辑来源保持真实旧root租约，不能捏造上传成功或新allocation"
            );
        }
        let (key, reason) = match s.plan_asset_scene_resources(
            context.device(),
            &invalid_scene,
            crate::canvas_scene::CanvasGizmoMode::Hidden,
            &plan,
        ) {
            Err(crate::canvas_wgpu::CanvasRenderError::InvalidTextureMipProvenance {
                texture_key,
                reason,
            }) => (texture_key, reason),
            Err(error) => panic!("需要实际绑定的mip用途拒绝，而非其他错误：{error}"),
            Ok(_) => panic!("未来Some Data不能作为实际{slot}采样，不能靠当前Legacy None绕过"),
        };
        assert_eq!(key, golden::key(3));
        drop(plan);
        let after = accounts.used();
        assert_eq!(
            after, before,
            "完整冷计划拒绝后全部原账本预留退款，不改renderer authority"
        );
        assert_eq!(
            s.resident_texture_budget.limit_bytes(),
            hard_limit,
            "合法别名和用途拒绝均不得提高硬额度"
        );
        let current_buffers = buffers(renderer);
        assert_eq!(old_buffers.len(), current_buffers.len());
        for (old, new) in old_buffers.iter().zip(&current_buffers) {
            assert_eq!(old.0, new.0);
            assert!(old.1.same_allocation(&new.1));
        }
        let current_groups = cache.test_bindings_with_resources();
        assert_eq!(groups.len(), current_groups.len());
        for (old, leases) in &groups {
            let (_, current) = current_groups
                .iter()
                .find(|(group, _)| group == old)
                .unwrap();
            assert_eq!(leases.len(), current.len());
            for (old, new) in leases.iter().zip(current) {
                assert!(old.same_allocation(new));
            }
        }
        for (index, (old, lease)) in textures.iter().enumerate() {
            let current = cache.test_asset_texture_with_resource(&golden::key(index));
            assert_eq!(old, &current.0);
            assert!(lease.same_allocation(&current.1));
        }
        f::json(
            &format!("e55-invalid-data-{slot}-admission"),
            serde_json::json!({
            "actual_texture_key":key,"actual_reason":reason,
            "actual_ledger_used_before":before,"actual_ledger_used_during_future_plan":during,
            "actual_ledger_used_after_reject_drop":after,
            "ledger_order":["geometry","textures","object_material_sampling","lod","target_uniform_shadow","local_lighting"],
            "actual_original_texture_leases":textures.iter().map(|(_,lease)|(lease.id(),lease.bytes())).collect::<Vec<_>>(),
            "claim":"actual current Legacy cache + future typedSome; real cold binding rejection and unchanged GPU owners"}),
        );
    }
}

fn buffers(renderer: &WgpuCanvasRenderer) -> Vec<BufferOwner> {
    let s = &renderer.scene;
    let input = &s.instance_buffers;
    let mut result = s
        .geometry_pages
        .test_pages()
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    if let Some(tables) = input.storage_buffers() {
        result.extend(
            tables
                .into_iter()
                .zip(input.storage_leases().unwrap())
                .map(|(buffer, lease)| (buffer.clone(), lease.clone())),
        );
    }
    for (buffer, lease) in [
        (input.bounds_buffer(), input.bounds_lease()),
        (input.material_buffer(), input.material_lease()),
    ] {
        if let (Some(buffer), Some(lease)) = (buffer, lease) {
            result.push((buffer.clone(), lease.clone()));
        }
    }
    result.extend(s.materials.as_ref().unwrap().test_sampling_owners());
    result
}
