//! 同一输入分别运行原光栅和分块管线。保留原始 R8 结果供两个进程逐字节核验。
use super::*;
#[test]
#[ignore = "真实 GPU 读取奇数分辨率完整视口的 AO"]
fn filter_odd_extent_preserves_tail_and_border() {
    let context = super::super::scene_msaa::fixture::context();
    let (source, assets) = fixture::scene(false);
    let mut enabled = renderer(
        &context,
        &source,
        &assets,
        config(SceneMsaaMode::Disabled, ScreenAoMode::Ssao, u64::MAX),
    );
    for extent in [[129, 67], [131, 75], [257, 131]] {
        let mut views = fixture::requests(&source, extent);
        views[0].rect.width = extent[0];
        let _ = encode(&mut enabled, &context, extent, &views[..1])
            .unwrap()
            .submit(&context);
        let targets = enabled.scene.targets.as_ref().unwrap();
        let tex = targets
            .screen_ao_allocation(super::super::super::targets::AttachmentRole::ScreenAoFiltered)
            .unwrap()
            .texture();
        let data =
            super::super::target_budget::support::read(tex, 1, context.device(), context.queue());
        assert_eq!(data.len(), (extent[0] * extent[1]) as usize);
        assert!(data.iter().any(|&x| x < 255));
        assert!(data.contains(&255));
        super::super::image::save(
            &format!("frame-ao-{}x{}", extent[0], extent[1]),
            "r8",
            &data,
        );
    }
}
