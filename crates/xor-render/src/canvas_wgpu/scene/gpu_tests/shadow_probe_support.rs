//! 历史64²自定义深度probe的owner适配；不代表生产target账本或成熟度验收。
pub(super) fn draw(
    scene: &super::super::SceneRenderer,
    encoder: &mut wgpu::CommandEncoder,
    uploads: &mut crate::canvas_wgpu::uploads::FrameUploads<'_>,
    view: &wgpu::TextureView,
) -> crate::production::RenderWorkStats {
    let resolution = view.texture().width();
    assert_eq!(view.texture().height(), resolution);
    let (_, lease) = crate::canvas_wgpu::resource_budget::ResourceBudget::with_initial(
        u64::MAX,
        u64::from(resolution) * u64::from(resolution) * 4,
    );
    scene.draw_shadow_family(
        encoder,
        uploads,
        super::super::shadow_families::ShadowFamilyRef {
            view,
            lease: &lease,
            representative_view: 0,
            resolution,
            family_slot: 0,
            cascade_count: 1,
            layer_views: &[],
        },
    )
}
