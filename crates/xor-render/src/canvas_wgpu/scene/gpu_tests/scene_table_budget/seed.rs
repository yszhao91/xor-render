//! 六表种子按WGSL逐字段独立推导，并核对真实Buffer descriptor与最后owner账本。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：逐ABI/descriptor/账本，287B及当前六表种子少1B构造前拒绝"]
fn seed_deficit_refuses_first_frame_and_keeps_user_low_limit() {
    let (device, _queue) = device(false);
    // 独立WGSL布局：Transform七vec4、Appearance/Ref各一、Meta三、Material十三、Bounds二。
    // 每vec4为16B；不读取生产种子总数来生成本次期望，历史80B材质/32B Meta不再适用。
    let expected: [u64; 6] = [7 * 16, 16, 16, 3 * 16, 13 * 16, 2 * 16];
    let seed_bytes: u64 = expected.into_iter().sum();
    let declared = crate::canvas_wgpu::scene::instance_buffers::budget::seed_parts(true, true);
    assert_eq!(
        declared,
        expected.map(Some),
        "生产准入须逐表匹配真实同版ABI"
    );
    let mut config = super::super::texture_uploads::config();
    config.gpu_visibility = true;
    config.gpu_spatial_visibility = true;
    // 保留原287B低额度拒绝；再校验当前ABI合计少1B，不能把提高额度当作测试修复。
    for limit in [287, seed_bytes - 1] {
        config.scene_table_budget_bytes = limit;
        assert_eq!(config.sanitized().scene_table_budget_bytes, limit);
        assert!(matches!(
            WgpuCanvasRenderer::try_with_config(&device, FORMAT, 1, config),
            Err(CanvasRenderError::GpuResourceBudgetExceeded {
                resource: "GPU场景表缓冲", requested_bytes, reserved_bytes: 0, max_bytes,
            }) if requested_bytes == seed_bytes && max_bytes == limit
        ));
    }
    // 精确边界只创建固定种子、不提交场景帧；原六Buffer及同配对lease必须逐项一致。
    config.scene_table_budget_bytes = seed_bytes;
    let renderer = WgpuCanvasRenderer::try_with_config(&device, FORMAT, 1, config).unwrap();
    assert_eq!(renderer.diagnostics().frame_index, 0);
    let retained = owners(&renderer);
    assert_eq!(retained.len(), expected.len());
    let actual: Vec<_> = retained
        .iter()
        .map(|(buffer, lease)| {
            assert_eq!(buffer.size(), lease.bytes(), "真实Buffer与收费票据必须配对");
            buffer.size()
        })
        .collect();
    assert_eq!(actual, expected);
    assert_eq!(memory(&renderer).current_capacity_bytes, seed_bytes);
    let account = budget(&renderer);
    assert_eq!(account.limit_bytes(), seed_bytes);
    assert_eq!(account.used_bytes(), seed_bytes);
    drop(renderer);
    assert_eq!(
        account.used_bytes(),
        seed_bytes,
        "实际旧host持六表时不得提前退款"
    );
    drop(retained);
    assert_eq!(account.used_bytes(), 0, "最后配对owner退出才退款");
    super::super::image::save(
        "scene-table-seed-contract",
        "json",
        &serde_json::to_vec_pretty(&serde_json::json!({
            "independent_vec4_counts":[7,1,1,3,13,2], "expected_bytes":expected,
            "actual_buffer_descriptor_bytes":actual, "production_seed_parts":declared,
            "rejected_limits":[287,seed_bytes-1], "exact_boundary":seed_bytes,
            "final_account_bytes":account.used_bytes(),
            "scope":"真实descriptor与逻辑lease；不是物理显存/帧率/完整图像验收"
        }))
        .unwrap(),
    );
}
