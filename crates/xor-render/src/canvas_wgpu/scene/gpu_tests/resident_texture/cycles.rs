//! 小额度多轮热更/删除/部分和全取消，最后回到baseline+current而非累计增长。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：多轮相同key更换/取消/非法末项/删除回收，bank稳定且最终仅current收费"]
fn repeated_updates_deletions_and_cancellations_do_not_accumulate_versions() {
    let (device, queue) = device(false);
    let scene = fixtures::scene();
    let initial = fixtures::assets([180, 30, 20, 255], 1, [37, 19], false);
    let mut renderer = make(&device, &scene, &initial, BASELINE + 3 * 2812);
    let actual = draw(&mut renderer, &device, &queue);
    compare(
        "resident-cycle-initial",
        &actual,
        &scene,
        &initial,
        &device,
        &queue,
    );
    settle(&mut renderer, &device);
    let bank_before = bank(&renderer);
    for round in 0..6 {
        let first = fixtures::assets(
            [20, 150 + round as u8, 30, 255],
            10 + round * 4,
            [37, 19],
            false,
        );
        renderer.set_assets(&first);
        let cancelled = encode(&mut renderer, &device, &queue).unwrap();
        let latest = if round % 2 == 0 {
            drop(cancelled); // 同revision的全取消恢复。
            first.clone()
        } else {
            let latest = fixtures::assets(
                [30, 20, 150 + round as u8, 255],
                11 + round * 4,
                [37, 19],
                false,
            );
            renderer.set_assets(&latest);
            let successor = encode(&mut renderer, &device, &queue).unwrap();
            drop(cancelled);
            let actual = successor.submit(&device, &queue);
            compare(
                &format!("resident-cycle-partial-{round}"),
                &actual,
                &scene,
                &latest,
                &device,
                &queue,
            );
            latest
        };
        let actual = draw(&mut renderer, &device, &queue);
        compare(
            &format!("resident-cycle-current-{round}"),
            &actual,
            &scene,
            &latest,
            &device,
            &queue,
        );
        settle(&mut renderer, &device);
        assert_eq!(
            renderer.scene.resident_texture_budget.used_bytes(),
            BASELINE + 2812
        );
        let mut deleted = latest.clone();
        if round % 3 == 2 {
            // 最终非法同key覆盖此前超额度大合法项，不能偷创建大图或前一小图。
            let oversized = fixtures::assets([200, 20, 20, 255], 12 + round * 4, [257, 257], true)
                .textures
                .remove(0);
            let mut invalid = latest.textures[0].clone();
            invalid.revision += 2;
            invalid.mips.clear();
            deleted.textures = vec![oversized, invalid];
        } else {
            deleted.textures.clear();
        }
        renderer.set_assets(&deleted);
        let missing = draw(&mut renderer, &device, &queue);
        compare(
            &format!("resident-cycle-delete-{round}"),
            &missing,
            &scene,
            &deleted,
            &device,
            &queue,
        );
        assert_eq!(texture_upload_bytes(&renderer), 0);
        settle(&mut renderer, &device);
        assert_current(&renderer, 0, 4, 4);
        assert_eq!(
            renderer.scene.resident_texture_budget.used_bytes(),
            BASELINE
        );
        for (actual, old) in bank(&renderer).iter().zip(&bank_before) {
            assert_eq!(actual.0, old.0);
            assert!(actual.1.same_allocation(&old.1));
        }
    }
    let final_assets = fixtures::assets([30, 20, 180, 255], 100, [37, 19], false);
    renderer.set_assets(&final_assets);
    let final_image = draw(&mut renderer, &device, &queue);
    compare(
        "resident-cycle-final",
        &final_image,
        &scene,
        &final_assets,
        &device,
        &queue,
    );
    settle(&mut renderer, &device);
    assert_eq!(
        renderer.scene.resident_texture_budget.used_bytes(),
        BASELINE + 2812
    );
    let stable = draw(&mut renderer, &device, &queue);
    frame::compare("resident-cycle-final-stable", &stable, &final_image);
    assert_eq!(texture_upload_bytes(&renderer), 0);
    assert_eq!(
        renderer
            .diagnostics()
            .resident_texture_memory
            .retained_capacity_bytes,
        0
    );
    settle(&mut renderer, &device);
    drop(bank_before);
    let budget = renderer.scene.resident_texture_budget.clone();
    drop(renderer);
    assert_eq!(budget.used_bytes(), 0);
}
