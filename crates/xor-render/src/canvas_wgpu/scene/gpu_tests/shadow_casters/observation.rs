//! 从实际Args/Visible/Meta/176B回读检查作者资格；不用目录JSON代替GPU生产者。
use super::{fixture as f, *};
use crate::canvas_wgpu::scene::{gpu_scene::TABLE_STRIDES, materials::MaterialParameters};
// 当前元数据已增加覆盖种子，材质表也有扩展层。不能按历史前缀长度跨行寻址。
const REF_WORDS: usize = TABLE_STRIDES[2] as usize / size_of::<u32>();
const META_WORDS: usize = TABLE_STRIDES[3] as usize / size_of::<u32>();
pub(super) fn caster(
    r: &WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    source: &CanvasSceneSnapshot,
    views: &[RenderCanvasRequest],
    label: &str,
) {
    let state = r
        .scene
        .shadow_casters
        .as_ref()
        .expect("opt-in实际Compute owner");
    let (args, visible, bins, candidates) = state.test_outputs();
    let args = f::words(ctx, args, &format!("{label}-args"));
    let visible = f::words(ctx, visible, &format!("{label}-visible"));
    let owned = state.test_resources();
    let params = f::words(ctx, &owned[0].0, &format!("{label}-params"));
    let metadata = r.scene.instance_buffers.storage_buffers().unwrap()[3];
    let metadata = f::words(ctx, metadata, &format!("{label}-metadata"));
    let stride = owned[0].0.size() as usize / 2 / 4;
    assert_eq!(bins as usize, r.scene.mesh.base_bins.len());
    let mut counts = Vec::new();
    for (family, input) in views.iter().enumerate() {
        let mask = input.view_camera.unwrap().camera.cull_mask.bits();
        assert_eq!(params[family * stride + 23], mask, "真实176B camera lane");
        assert_eq!(
            params[family * stride + 27],
            source.lights[0].shadow_caster_mask.bits(),
            "真实caster lane不ANDillum"
        );
        for (bin, physical) in r.scene.mesh.base_bins.iter().enumerate() {
            let batch = &r.scene.mesh.batches[physical.base_batch as usize];
            let expected: Vec<u32> = batch
                .instances
                .clone()
                .filter(|&draw| {
                    let id = r.scene.mesh.instance_objects[draw as usize]
                        .as_ref()
                        .unwrap();
                    let author = source.objects.iter().find(|o| &o.id == id).unwrap();
                    let policy = author.shadow_caster_policy;
                    author.renderable
                        && author.cast_shadows
                        && batch.material.surface.alpha_mode != RenderAlphaMode::Blend
                        && (author.visible || policy == CanvasShadowCasterPolicy::CastWhenHidden)
                        && (policy != CanvasShadowCasterPolicy::CameraVisible
                            || author.layers.bits() & mask != 0)
                        && author.lighting_layers.bits()
                            & source.lights[0].shadow_caster_mask.bits()
                            != 0
                })
                .collect();
            let slot = (family * bins as usize * 2 + bin) * 5;
            let base = family as u32 * candidates + batch.instances.start;
            assert_eq!(
                &args[slot..slot + 5],
                &[
                    physical.geometry.triangles.end - physical.geometry.triangles.start,
                    expected.len() as u32,
                    physical.geometry.triangles.start,
                    0,
                    if r.scene.indirect_index_mode.global_first_instance() {
                        base
                    } else {
                        0
                    }
                ]
            );
            assert_eq!(
                &visible[base as usize..base as usize + expected.len()],
                expected
            );
            counts.push(expected.len());
        }
    }
    let refs = f::words(
        ctx,
        r.scene.instance_buffers.storage_buffers().unwrap()[2],
        &format!("{label}-refs"),
    );
    for (draw, id) in r.scene.mesh.instance_objects.iter().enumerate() {
        let author = source
            .objects
            .iter()
            .find(|o| Some(&o.id) == id.as_ref())
            .unwrap();
        let slot = refs[draw * REF_WORDS] as usize;
        assert_eq!(
            &metadata[slot * META_WORDS + 4..slot * META_WORDS + 8],
            &[
                author.layers.bits(),
                author.lighting_layers.bits(),
                author.shadow_caster_policy.metadata_flags(author.visible),
                0
            ]
        );
    }
    assert!(counts.iter().any(|&count| count > 0), "真实非空Count→Args");
    let memory = state.memory();
    f::json(
        &format!("{label}-owners"),
        serde_json::json!({"memory":memory,"buffers":owned.iter().map(|(b,l)|serde_json::json!({"actual_bytes":b.size(),"lease":l.id(),"charged_bytes":l.bytes()})).collect::<Vec<_>>() ,"bin_instance_counts":counts}),
    );
}

pub(super) fn depth(
    r: &WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    slot: usize,
    label: &str,
    nonclear: bool,
) -> Vec<u32> {
    super::super::geometry_paging::shadow_probe::read_family_with_coverage(
        r,
        ctx,
        slot as u32,
        label,
        nonclear,
    )
}

pub(super) fn mask_binding(r: &WgpuCanvasRenderer, ctx: &Arc<GpuContext>, label: &str) {
    let draw = r
        .scene
        .mesh
        .instance_objects
        .iter()
        .position(|id| id.as_deref() == Some("hidden-mask"))
        .unwrap();
    let batch = r
        .scene
        .mesh
        .batches
        .iter()
        .find(|b| b.instances.contains(&(draw as u32)))
        .unwrap();
    assert_eq!(batch.material.surface.alpha_mode, RenderAlphaMode::Mask);
    let group = r
        .scene
        .materials
        .as_ref()
        .unwrap()
        .bind_group(&batch.material_key);
    let sampling = super::super::texture_residency::sampling_probe::words_with_group(
        r,
        ctx,
        &format!("{label}-mask-sampling48"),
        Some(group),
    );
    let mut expected = vec![1.0f32.to_bits(); 10];
    expected.extend([0; 2]);
    assert_eq!(sampling, expected, "实际原Mask BG的Full48B，不借CPU镜像");
    if r.scene.pipelines.storage_instances {
        let refs = f::words(
            ctx,
            r.scene.instance_buffers.storage_buffers().unwrap()[2],
            &format!("{label}-mask-refs"),
        );
        let material = f::words(
            ctx,
            r.scene.instance_buffers.material_buffer().unwrap(),
            &format!("{label}-material"),
        );
        let slot = refs[draw * REF_WORDS + 3] as usize;
        assert_eq!(
            material[slot * MaterialParameters::WORDS
                + std::mem::offset_of!(MaterialParameters, flags) / size_of::<u32>()
                + 3],
            0.5f32.to_bits(),
            "当前材质行真实Mask阈值"
        );
    }
}
