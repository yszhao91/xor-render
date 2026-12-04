//! 历史上传重放不得把原帧附件读者票据传给空视口命令。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：首帧上传未清时NoRender重放，原帧取消/提交后空命令不继承附件收费"]
fn no_render_replay_does_not_inherit_original_attachment_read_leases() {
    let (device, queue) = device(false);
    let seed = uniform_capacity(&device);
    let scene = super::super::texture_uploads::scene();
    let assets = super::super::texture_uploads::assets([180, 30, 20, 255], 1, [37, 19]);
    for submit_original in [false, true] {
        let mut renderer = renderer(&device, &scene, &assets, 49164 + seed);
        let actual = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
        let budget = renderer.scene.target_budget.clone();
        let original_transfers = renderer.upload_pool.test_pending_transfer_count();
        assert!(
            original_transfers > 2,
            "首帧必须仍持真实纹理/几何/Uniform上传"
        );
        assert!(renderer.diagnostics().frame_upload_bytes > 544);
        assert_eq!(budget.used_bytes(), 49164 + seed);

        // 不submit、不begin清理首帧；NoRender1真实render必须面对非空历史上传。
        let first_empty =
            encode_requests(&mut renderer, &device, &queue, [64, 64], [64, 64], &[]).unwrap();
        assert!(
            first_empty.hdr.is_none(),
            "空消费不得被测试HDR探针追加附件读者"
        );
        assert_eq!(
            renderer.upload_pool.test_pending_transfer_count(),
            original_transfers
        );
        let held_empty_command = first_empty.encoder.finish();
        if submit_original {
            queue.submit([actual.encoder.finish()]);
            wait(&device);
        } else {
            drop(actual);
            assert_eq!(
                renderer.upload_pool.test_pending_transfer_count(),
                original_transfers,
                "原帧取消不能使此专项退化为历史上传已清空"
            );
        }

        // NoRender1尚由host持有；取消分支中NoRender2仍重放首帧上传并真正submit。
        let second_empty =
            encode_requests(&mut renderer, &device, &queue, [64, 64], [64, 64], &[]).unwrap();
        assert!(second_empty.hdr.is_none());
        if !submit_original {
            assert_eq!(
                renderer.upload_pool.test_pending_transfer_count(),
                original_transfers
            );
        }
        queue.submit([second_empty.encoder.finish()]);
        wait(&device);
        drop(renderer.upload_pool.begin(&device).unwrap());
        assert_eq!(
            renderer.upload_pool.test_pending_transfer_count(),
            0,
            "后空帧完成后须清理整个完成前缀，原空命令仍在host手中"
        );
        assert_eq!(
            budget.used_bytes(),
            49164 + seed,
            "当前缓存仍是唯一合法附件所有者"
        );
        drop(renderer);
        assert_eq!(
            budget.used_bytes(),
            seed,
            "host仍持NoRender1时，复制重放只保留Scene/Post Uniform，不继承HDR/depth/Bloom/shadow纯读"
        );
        drop(held_empty_command);
        assert_eq!(budget.used_bytes(), 0);
    }
}
