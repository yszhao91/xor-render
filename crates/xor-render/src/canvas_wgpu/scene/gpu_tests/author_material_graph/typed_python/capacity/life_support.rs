//! 只装配真实Owner与原捕获流程，旧/新编码统一按创建顺序提交。
use super::*;
pub(super) fn arcs(
    renderer: &WgpuCanvasRenderer,
) -> Vec<Arc<crate::canvas_wgpu::scene::material_programs::AuthorProgramOwner>> {
    let mut owners = renderer.scene.pipelines.author_programs.test_owners();
    owners.extend(
        renderer
            .scene
            .surface_outputs
            .test_author_owners()
            .into_iter()
            .map(|v| v.owner),
    );
    owners.sort_by_key(|v| Arc::as_ptr(v) as usize);
    owners.dedup_by(|a, b| Arc::ptr_eq(a, b));
    owners
}
pub(super) fn pending(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    normal: bool,
) -> capture::Pending {
    let mut requests = super::super::super::fixture::requests(scene);
    requests[0].auxiliary_outputs.normal_roughness = normal;
    capture::encode(renderer, context, &requests).unwrap()
}
pub(super) fn reference(
    context: &Arc<xor_gpu::GpuContext>,
    f: &fixture::Fixture,
    scene: &CanvasSceneSnapshot,
    normal: bool,
    label: &str,
) -> capture::Capture {
    let mut renderer = fixture::renderer(context, f);
    renderer.set_scene(scene);
    capture::submit(
        pending(&mut renderer, context, scene, normal),
        context,
        label,
    )
}
pub(super) fn assert_reused(
    before: &[measure::Owner],
    after: &[measure::Owner],
    removed: Option<[u8; 32]>,
) {
    for old in before {
        if removed.is_some_and(|removed| old.selected.contains(&removed)) {
            continue;
        }
        let new = after
            .iter()
            .find(|v| {
                v.domain == old.domain
                    && v.family == old.family
                    && v.raster == old.raster
                    && v.role == old.role
                    && v.selected == old.selected
            })
            .expect("未删除的Main/Surface/Wind/Control选择仍须保留");
        assert_eq!(new.identity, old.identity, "无关PSO不能被目录变化重建");
    }
}
pub(super) fn edit(
    f: &fixture::Fixture,
    offset: usize,
) -> (RenderAssetSnapshot, CanvasSceneSnapshot) {
    let index = f.programs.len() - 1;
    let program = programs::compile(index + offset, true);
    let mut assets = f.assets.clone();
    assets.materials[index].revision += offset as u64;
    assets.materials[index].program =
        Some(xor_asset::ReadyMaterialProgram::from_surface(program.value));
    let mut reference = f.reference.clone();
    reference.objects[index]
        .material
        .inline_surface
        .emissive_color = programs::color(index + offset);
    reference.objects[index].material.inline_surface.roughness =
        programs::roughness(index + offset);
    (assets, reference)
}
