//! 每项只留下一个真正M1消费者，再提交完成验证输入表最后owner退款。
use super::{
    consumers::{record, Consumer},
    fixture::*,
    *,
};

#[test]
#[ignore = "真实GPU：实际M1Depth/Selection隔离纯Read保持GPU表最后owner收费"]
fn m1_depth_and_selection_readers_keep_last_gpu_versions_charged() {
    let (device, queue) = device(false);
    let first_scene = scene(4);
    let next_scene = scene(32);
    let assets = assets(1);
    let config = config(1 << 30, true);
    for consumer in [Consumer::M1Depth, Consumer::Selection] {
        let mut renderer = renderer(&device, &first_scene, &assets, config);
        draw(&mut renderer, &device, &queue);
        settle(&mut renderer, &device);
        assert!(
            renderer.scene.instance_buffers.storage_buffers().is_some(),
            "不能跳过实际Storage生产路径"
        );
        for pass in [
            ProductionPass::ShadowMap,
            ProductionPass::HdrForward,
            ProductionPass::SeedSelection,
            ProductionPass::OccluderDepth,
            ProductionPass::HzbBuild,
        ] {
            assert!(renderer.diagnostics().passes.contains(&pass));
        }
        assert!(renderer.diagnostics().occlusion_producer.recorded);
        assert!(renderer.diagnostics().occlusion_producer.seed_candidates > 0);
        let ledger = budget(&renderer);
        let old_buffers = table_owners(&renderer);
        let capacities: Vec<_> = old_buffers
            .iter()
            .map(|(buffer, _)| buffer.size())
            .collect();
        assert_eq!(
            capacities.iter().sum::<u64>(),
            memory(&renderer).current_capacity_bytes
        );
        let read = record(&mut renderer, &device, &queue, consumer);
        renderer.set_scene(&next_scene);
        let next = draw(&mut renderer, &device, &queue);
        settle(&mut renderer, &device);
        let new_buffers = table_owners(&renderer);
        for ((_, old), (_, new)) in old_buffers.iter().zip(&new_buffers) {
            assert!(
                !old.same_allocation(new),
                "增长必须替换这五个实际Buffer，不能把共享版本误计为旧读者"
            );
        }
        drop((old_buffers, new_buffers));
        let current = memory(&renderer).current_capacity_bytes;
        let consumer_bytes = consumer.retained_bytes(&capacities);
        assert_eq!(
            ledger.used_bytes(),
            current + consumer_bytes,
            "{consumer:?} 实际消费者必须独立保持其输入容量"
        );
        // 所持命令随后真正提交到同一设备；完成回调而非CPU候选数证明消费寿命结束。
        queue.submit([read.command]);
        frame::wait(&device);
        drop(read.output);
        settle(&mut renderer, &device);
        assert_eq!(
            ledger.used_bytes(),
            current,
            "{consumer:?} 提交完成后最后旧owner须退款"
        );
        frame::compare(
            &format!("binding-reader-{}-next", consumer.label()),
            &next,
            &fresh(&device, &queue, &next_scene, &assets, config),
        );
        drop(renderer);
        assert_eq!(ledger.used_bytes(), 0);
    }
    super::super::image::save("binding-reader-contract", "json", br#"{"consumers":["M1Depth","SeedSelection"],"performance":"UNMEASURED","native":"UNVERIFIED"}"#);
}
