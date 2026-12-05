//! 实际浅背景余线可读性与原Game材质/选择/hover/整数ID/ReverseZ，复用原共同帧GPU入口。
use super::*;

pub(super) fn assert_cad_idle_color(color: &[u8]) {
    assert!(
        color[..3].iter().all(|channel| *channel < 100),
        "CAD原生余线须复用原轮廓深色，不能落回近背景的面材质: {color:?}"
    );
    assert_eq!(color[3], 255);
}

#[test]
#[ignore = "真实GPU：CAD浅背景余线/橙选中/青hover，Game材质与同一ID/ReverseZ保持"]
fn cad_native_loose_line_contrast_and_interaction_use_existing_edge_policy() {
    for attributes in [false, true] {
        let context = shared_surface::fixture::context(attributes);
        for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
            let (mut scene, assets) = fixture::scene();
            let mut renderer = fixture::renderer(&context, samples, &scene, &assets);
            let requests = fixture::requests(&scene);
            for state in 0..3 {
                scene.objects[0].selected = state == 1;
                scene.objects[0].hovered = state == 2;
                renderer.set_scene(&scene);
                let (rgba, copies, hits) = shared_surface::submit(
                    shared_surface::encode(
                        &mut renderer,
                        &context,
                        shared_surface::EXTENT,
                        &requests,
                    )
                    .unwrap(),
                    &context,
                    &format!(
                        "native-cad-contrast-a{attributes}-s{}-state{state}",
                        samples.sample_count()
                    ),
                );
                assert_eq!(hits.len(), 4);
                assert!(hits
                    .iter()
                    .all(|h| h.object_id.as_deref() == Some("near-source")));
                for (metadata, depth, _, ids) in copies {
                    let at = (24 * 96 + metadata.rect.x + 12) as usize;
                    let color = &rgba[at * 4..at * 4 + 4];
                    assert_ne!(ids[at], 0);
                    assert!(
                        (depth[at] - (10.0 - 3.0) / 9.9).abs() < 2e-6,
                        "只改显示颜色，不能取消真实线深度遮挡合同"
                    );
                    if metadata.rect.x == 0 {
                        assert!(
                            u16::from(color[0]) > u16::from(color[1]) + 20,
                            "Game必须始终保原红材质，不泄漏编辑器选择或hover染色: {color:?}"
                        );
                    } else if state == 1 {
                        assert!(
                            u16::from(color[0]) > u16::from(color[1]) + 20
                                && u16::from(color[1]) > u16::from(color[2]) + 20,
                            "原selected政策须真实画橙色: {color:?}"
                        );
                    } else if state == 2 {
                        assert!(
                            u16::from(color[1]) > u16::from(color[0]) + 20
                                && u16::from(color[2]) > u16::from(color[0]) + 20,
                            "原hover政策须真实画青色: {color:?}"
                        );
                    } else {
                        assert_cad_idle_color(color);
                        let blank = (12 * 96 + metadata.rect.x + 12) as usize;
                        let bg = &rgba[blank * 4..blank * 4 + 4];
                        assert!(
                            bg[..3].iter().all(|c| *c > 150),
                            "必须是实际浅色背景而非黑底夹具: {bg:?}"
                        );
                        for axis in 0..3 {
                            assert!(u16::from(bg[axis]) > u16::from(color[axis]) + 100);
                        }
                        assert_eq!(ids[blank], 0);
                        assert_eq!(depth[blank], 0.);
                    }
                }
            }
        }
    }
}
