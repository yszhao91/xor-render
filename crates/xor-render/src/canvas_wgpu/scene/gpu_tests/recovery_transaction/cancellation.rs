//! 权威恢复帧再次取消必须再次完整重建；固定bank保留，资产与对象版本重新上传。
use super::super::resident_texture::{fixtures, support as resident};
use super::*;

#[test]
#[ignore = "真实GPU：实际恢复encoder再次取消，随后恢复替换对象/纹理并保留bank，与fresh HDR一致"]
fn a_cancelled_recovery_is_rebuilt_again_without_borrowing_its_unsubmitted_data() {
    for storage in [true, false] {
        let (device, queue) = support::gpu_device(storage);
        let config = support::config(131072);
        let base = fixtures::scene();
        let red = fixtures::assets([180, 30, 20, 255], 1, [37, 19], true);
        let green = fixtures::assets([30, 180, 20, 255], 2, [37, 19], true);
        let mut renderer = support::configured(&device, &base, &red, config);
        support::assert_layout(&renderer, storage);
        let prior = support::draw(&mut renderer, &device, &queue, [80, 80]);
        support::settle(&mut renderer, &device);
        let bank = resident::bank(&renderer);
        let mut changed = base.clone();
        changed.objects[0].position[0] = 0.13;
        renderer.set_assets(&green);
        renderer.set_scene(&changed);
        drop(frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap());
        support::assert_rebuild(&mut renderer, &device);
        let recovery = frame::encode(&mut renderer, &device, &queue, [80, 80]).unwrap();
        assert!(
            renderer.diagnostics().uploaded_vertex_bytes > 0
                && renderer.diagnostics().uploaded_index_bytes > 0
        );
        let cancelled_buffers = state::buffers(&renderer);
        let cancelled_texture = resident::owner(&renderer, "paint");
        drop(recovery);
        support::assert_rebuild(&mut renderer, &device);
        let actual = support::draw(&mut renderer, &device, &queue, [80, 80]);
        for (old, new) in cancelled_buffers.iter().zip(state::buffers(&renderer)) {
            assert_ne!(*old, new, "恢复不得借用已取消的新buffer内容");
        }
        let current = resident::owner(&renderer, "paint");
        assert_ne!(current.0, cancelled_texture.0);
        assert!(!current.1.same_allocation(&cancelled_texture.1));
        for (old, new) in bank.iter().zip(resident::bank(&renderer)) {
            assert_eq!(old.0, new.0);
            assert!(old.1.same_allocation(&new.1));
        }
        let expected = support::fresh(&device, &queue, &changed, &green, config, [80, 80]);
        support::compare(
            &format!("recovery-recancel-storage{storage}"),
            &actual,
            &expected,
        );
        assert_ne!(
            actual.hdr, prior.hdr,
            "同尺寸真实Fragment必须响应绿色新资产"
        );
        raw::asset(
            &renderer,
            &device,
            &queue,
            &green,
            &format!("recovery-recancel-green-storage{storage}"),
        );
        support::assert_settled(&mut renderer, &device);
        let steady = support::draw(&mut renderer, &device, &queue, [80, 80]);
        assert_eq!(renderer.diagnostics().scene_upload_bytes(), 0);
        assert_eq!(
            resident::texture_upload_bytes(&renderer),
            0,
            "成功恢复后的稳定帧不得再次Copy纹理"
        );
        assert_eq!(
            renderer.diagnostics().local_lighting.uploaded_light_bytes,
            0
        );
        assert_eq!(steady, actual);
        support::assert_settled(&mut renderer, &device);
    }
}
