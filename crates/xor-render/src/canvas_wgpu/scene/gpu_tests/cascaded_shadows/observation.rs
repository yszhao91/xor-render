//! GPU原Args/Visible与同一Raster BG的400/16B观察；JSON仅描述这些原件。
use super::{fixture as f, *};
use crate::canvas_wgpu::scene::shadow_cascades::ShadowSliceKey;
use crate::canvas_wgpu::scene::{alpha_coverage::stable_seed, gpu_scene::TABLE_STRIDES};
mod depth;
mod material;
mod uniforms;
pub(in crate::canvas_wgpu::scene::gpu_tests) use depth::depth;
pub(super) use material::material;
pub(super) use uniforms::uniforms;

pub(super) fn caster(
    renderer: &WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    views: &[RenderCanvasRequest],
    label: &str,
    uniforms: &[Vec<u32>],
) {
    let resolved = crate::canvas_wgpu::views::FrameViewsPlan::plan(
        views,
        f::EXTENT,
        &crate::canvas_wgpu::camera::OrbitCamera::default(),
        u32::MAX,
    )
    .unwrap();
    let caster = renderer
        .scene
        .shadow_casters
        .as_ref()
        .expect("CSM独立实际Compute");
    let graph = caster.graph_layout();
    let (args, visible, bins, candidates) = caster.test_outputs();
    let args = f::words(ctx, args, &format!("{label}-args"));
    let visible = f::words(ctx, visible, &format!("{label}-visible"));
    let owners = caster.test_resources();
    let params = f::words(ctx, &owners[0].0, &format!("{label}-params176"));
    let metadata = f::words(
        ctx,
        renderer.scene.instance_buffers.storage_buffers().unwrap()[3],
        &format!("{label}-metadata"),
    );
    let references = f::words(
        ctx,
        renderer.scene.instance_buffers.storage_buffers().unwrap()[2],
        &format!("{label}-refs"),
    );
    let stride = owners[0].0.size() as usize / graph.route_count as usize / 4;
    let reference_words = TABLE_STRIDES[2] as usize / size_of::<u32>();
    let metadata_words = TABLE_STRIDES[3] as usize / size_of::<u32>();
    assert_eq!(graph.route_count, graph.family_count * graph.cascade_count);
    assert_eq!(owners.len(), 7);
    let mut counts = Vec::new();
    for family in renderer.scene.shadow_families.families() {
        let mask = resolved.views()[family.representative_view as usize].cull_mask;
        for cascade in 0..graph.cascade_count {
            let route = family.family_slot * graph.cascade_count + cascade;
            let p = &params[route as usize * stride..];
            assert_eq!(
                &p[..16],
                &uniforms[family.family_slot as usize]
                    [cascade as usize * 16..cascade as usize * 16 + 16],
                "Count与Raster/FS必须消费同一获准矩阵bits"
            );
            assert_eq!(&p[16..20], &[candidates, bins, route, route * candidates]);
            assert_eq!(p[23], mask);
            assert_eq!(p[27], scene.lights[0].shadow_caster_mask.bits());
            for (bin, physical) in renderer.scene.mesh.base_bins.iter().enumerate() {
                let batch = &renderer.scene.mesh.batches[physical.base_batch as usize];
                let row = &args[(route as usize * bins as usize * 2 + bin) * 5..][..5];
                assert_eq!(
                    row[0],
                    physical.geometry.triangles.end - physical.geometry.triangles.start
                );
                assert_eq!(row[2], physical.geometry.triangles.start);
                assert_eq!(row[3], 0);
                let base = route * candidates + batch.instances.start;
                assert_eq!(
                    row[4],
                    if renderer.scene.indirect_index_mode.global_first_instance() {
                        base
                    } else {
                        0
                    }
                );
                assert!(row[1] <= batch.instances.end - batch.instances.start);
                for &source in &visible[base as usize..base as usize + row[1] as usize] {
                    assert!(batch.instances.contains(&source));
                    let id = renderer.scene.mesh.instance_objects[source as usize]
                        .as_ref()
                        .unwrap();
                    let author = scene.objects.iter().find(|o| &o.id == id).unwrap();
                    let policy = author.shadow_caster_policy;
                    assert!(
                        author.renderable
                            && author.cast_shadows
                            && (author.visible
                                || policy == CanvasShadowCasterPolicy::CastWhenHidden)
                            && (policy != CanvasShadowCasterPolicy::CameraVisible
                                || author.layers.bits() & mask != 0)
                            && author.lighting_layers.bits()
                                & scene.lights[0].shadow_caster_mask.bits()
                                != 0
                    );
                    // 按上传表的正式步长解码实际GPU行，分别核对源身份、层和覆盖种子。
                    let reference =
                        &references[source as usize * reference_words..][..reference_words];
                    let row = &metadata[reference[0] as usize * metadata_words..][..metadata_words];
                    assert_eq!(&row[..3], &[reference[1], 1, reference[2]]);
                    assert_eq!(
                        &row[4..8],
                        &[
                            author.layers.bits(),
                            author.lighting_layers.bits(),
                            policy.metadata_flags(author.visible),
                            0
                        ]
                    );
                    assert_eq!(row[8..12], stable_seed(id));
                }
                counts.push(row[1]);
            }
        }
    }
    assert!(counts.iter().any(|&n| n > 0), "实际Count→非零Args");
    let actual_bytes: u64 = owners
        .iter()
        .map(|(b, l)| {
            assert_eq!(b.size(), l.bytes());
            b.size()
        })
        .sum();
    assert_eq!(caster.memory().shadow_caster_capacity_bytes, actual_bytes);
    f::json(
        &format!("{label}-caster-owners"),
        serde_json::json!({"family_count":graph.family_count,
        "cascade_count":graph.cascade_count,"route_count":graph.route_count,"actual_bytes":actual_bytes,
        "memory":caster.memory(),"counts":counts,
        "owners":owners.iter().map(|(b,l)|serde_json::json!({"bytes":b.size(),"lease":l.id(),"charged":l.bytes()})).collect::<Vec<_>>() }),
    );
}
