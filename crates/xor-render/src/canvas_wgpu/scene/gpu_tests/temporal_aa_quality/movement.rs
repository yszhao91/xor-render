//! 有效刚体Delta、遮挡揭露、logical view重排与实际4×Reactive覆盖。
use super::*;

#[test]
#[ignore = "真实GPU：TAA移动遮挡/slot与atlas重排隔离、Blend原覆盖及四样本max解析"]
fn production_temporal_aa_rejects_disocclusion_and_resolves_reactive_actual_samples() {
    let context = fixture::context();
    for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
        let prefix = format!("e69-rejection-s{}", samples.sample_count());
        // 大前景Opaque产生可独立辨认的深度/ID揭露区域；不通过Full切换抹掉历史。
        let (mut scene, assets) = geometry::data(false);
        for layer in [1, 2] {
            let mut occluder = scene
                .objects
                .iter()
                .find(|o| o.id == format!("bars-{layer}"))
                .unwrap()
                .clone();
            occluder.id = format!("occluder-{layer}");
            occluder.mesh_asset = Some("quad".into());
            occluder.scale = [0.3, 0.65, 1.];
            occluder.position = [-0.45, 0., 0.3];
            scene.objects.push(occluder);
        }
        // 该合同检查大面积揭露，不让静态细线的3×3前景代理占据所有背景候选。
        scene
            .objects
            .retain(|object| !object.id.starts_with("bars-"));
        let mut requests = fixture::requests(1, false);
        let mut renderer = fixture::renderer(&context, &scene, &assets, samples, true);
        capture::draw(
            &mut renderer,
            &context,
            EXTENT,
            &requests,
            &format!("{prefix}-first"),
        );
        let old = capture::draw(
            &mut renderer,
            &context,
            EXTENT,
            &requests,
            &format!("{prefix}-old"),
        );
        fixture::move_object(&mut renderer, "occluder-1", [0.45, 0., 0.3]);
        fixture::move_object(&mut renderer, "occluder-2", [0.45, 0., 0.3]);
        let moved = capture::draw(
            &mut renderer,
            &context,
            EXTENT,
            &requests,
            &format!("{prefix}-moved"),
        );
        oracle::view_colors(&moved, &requests);
        let disoccluded = disocclusion(&old, &moved);
        assert!(
            disoccluded > 8,
            "必须实际出现不同ID/深度的揭露像素，不接受空夹具"
        );
        // 同logical ID换slot和atlas位置，不能取旧slot其他view的颜色。
        requests.reverse();
        for request in &mut requests {
            request.rect.x = EXTENT[0] / 2 - request.rect.x;
        }
        let reordered = capture::draw(
            &mut renderer,
            &context,
            EXTENT,
            &requests,
            &format!("{prefix}-reordered-atlas"),
        );
        oracle::view_colors(&reordered, &requests);
        let (mut blend_scene, blend_assets) = geometry::data(true);
        // 保留可辨认checker背景，薄杆不应占满揭露合同的3×3同ID内部。
        blend_scene
            .objects
            .retain(|object| !object.id.starts_with("bars-"));
        let mut blend = fixture::renderer(&context, &blend_scene, &blend_assets, samples, true);
        let requests = fixture::requests(1, false);
        capture::draw(
            &mut blend,
            &context,
            EXTENT,
            &requests,
            &format!("{prefix}-blend-first"),
        );
        let mut blended = capture::draw(
            &mut blend,
            &context,
            EXTENT,
            &requests,
            &format!("{prefix}-blend-steady"),
        );
        let single_sample_pixels = reactive::check(&blended, samples.sample_count());
        // 已提交的透明颜色保持四帧，再只改刚体位置；不以材质/Full变化重置history。
        for phase in 3..=4 {
            blended = capture::draw(
                &mut blend,
                &context,
                EXTENT,
                &requests,
                &format!("{prefix}-blend-held-{phase}"),
            );
        }
        fixture::move_object(&mut blend, "blend-1", [2.5, 0., 0.2]);
        fixture::move_object(&mut blend, "blend-2", [2.5, 0., 0.2]);
        let removed = capture::draw(
            &mut blend,
            &context,
            EXTENT,
            &requests,
            &format!("{prefix}-blend-rigid-removed"),
        );
        let previous_reactive_rejected = removed_blend(&blended, &removed);
        assert!(
            previous_reactive_rejected > 20,
            "必须实际揭露同一opaque背景且旧颜色含Blend"
        );
        evidence::json(
            &format!("{prefix}-summary"),
            serde_json::json!({
            "samples":samples.sample_count(),"disoccluded_inner_pixels":disoccluded,
            "reactive_exactly_one_sample_pixels":single_sample_pixels,
            "removed_blend_same_opaque_pixels":previous_reactive_rejected,
            "slot_and_atlas_reorder":true,"rigid_delta":true,
            "scope":"静态/刚体与保守Blend拒绝；不证明透明motion/形变/完整生产质量"}),
        );
    }
}
fn disocclusion(old: &capture::Capture, current: &capture::Capture) -> usize {
    let ids = |bytes: &[u8]| {
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_le_bytes(*b))
            .collect::<Vec<_>>()
    };
    let old_ids = ids(&old.id);
    let current_ids = ids(&current.id);
    let mut count = 0;
    for y in 4..EXTENT[1] - 4 {
        for x in 4..EXTENT[0] - 4 {
            if x.abs_diff(EXTENT[0] / 2) < 3 {
                continue;
            }
            let i = (y * EXTENT[0] + x) as usize;
            let old_depth = f32::from_le_bytes(old.depth[i * 4..i * 4 + 4].try_into().unwrap());
            let depth = f32::from_le_bytes(current.depth[i * 4..i * 4 + 4].try_into().unwrap());
            if old_ids[i] == 0
                || current_ids[i] == 0
                || old_ids[i] == current_ids[i]
                || old_depth <= depth
            {
                continue;
            }
            // 避开轮廓一像素扩张代理；揭露内部周围9tap同一当前对象。
            let same = (-1i32..=1).all(|dy| {
                (-1i32..=1).all(|dx| {
                    let j = ((y as i32 + dy) * EXTENT[0] as i32 + x as i32 + dx) as usize;
                    current_ids[j] == current_ids[i]
                })
            });
            if !same {
                continue;
            }
            count += 1;
            assert_eq!(
                &current.candidate[i * 8..i * 8 + 8],
                &current.current[i * 8..i * 8 + 8],
                "不同对象/深度的揭露内部必须拒绝旧历史"
            );
        }
    }
    count
}

/// 旧真实Reactive全覆盖而当前无Reactive的内部，原opaque身份/深度不变。
/// 实测旧HDR含Blend颜色才计入，避免空夹具或只靠CPU预测透明覆盖。
fn removed_blend(old: &capture::Capture, current: &capture::Capture) -> usize {
    let old_colors = oracle::pixels(&old.current);
    let current_colors = oracle::pixels(&current.current);
    let id = |capture: &capture::Capture, i: usize| {
        u32::from_le_bytes(capture.id[i * 4..i * 4 + 4].try_into().unwrap())
    };
    let mut count = 0;
    for y in 4..EXTENT[1] - 4 {
        for x in 4..EXTENT[0] - 4 {
            if x.abs_diff(EXTENT[0] / 2) < 3 {
                continue;
            }
            let i = (y * EXTENT[0] + x) as usize;
            let token = id(current, i);
            if token == 0
                || id(old, i) != token
                || old.depth[i * 4..i * 4 + 4] != current.depth[i * 4..i * 4 + 4]
                || old_colors[i][1] <= current_colors[i][1] + 0.1 / 64.0
            {
                continue;
            }
            let covered = (-1i32..=1).all(|dy| {
                (-1i32..=1).all(|dx| {
                    let j = ((y as i32 + dy) * EXTENT[0] as i32 + x as i32 + dx) as usize;
                    old.reactive[j] == 255
                        && current.reactive[j] == 0
                        && id(old, j) == token
                        && id(current, j) == token
                })
            });
            if !covered {
                continue;
            }
            count += 1;
            assert_eq!(
                &current.candidate[i * 8..i * 8 + 8],
                &current.current[i * 8..i * 8 + 8],
                "移走透明后同一opaque背景必须拒绝旧Reactive颜色，pixel=({x},{y})",
            );
        }
    }
    count
}
