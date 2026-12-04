//! 独立作者input资格/等级期望检查实际Args与ordered source；相邻fragment共享地址。
use super::*;

fn eligible(
    renderer: &WgpuCanvasRenderer,
    scene: &CanvasSceneSnapshot,
    draw: u32,
    mask: u32,
) -> bool {
    let id = renderer.scene.mesh.instance_objects[draw as usize]
        .as_deref()
        .unwrap();
    scene
        .objects
        .iter()
        .find(|object| object.id == id)
        .unwrap()
        .layers
        .bits()
        & mask
        != 0
}

pub(super) fn verify_base(
    context: &Arc<GpuContext>,
    renderer: &WgpuCanvasRenderer,
    scene: &CanvasSceneSnapshot,
    mask: u32,
    label: &str,
) {
    let visibility = renderer.scene.visibility.as_ref().unwrap();
    let (args, visible, count, candidates) = visibility.test_outputs();
    let args = fixture::words(context, args, &format!("{label}-args"));
    let visible = fixture::words(context, visible, &format!("{label}-visible"));
    let mesh = &renderer.scene.mesh;
    assert_eq!(count as usize, mesh.base_bins.len());
    for view in 0..2usize {
        for (index, bin) in mesh.base_bins.iter().enumerate() {
            let sources = mesh.batches[bin.base_batch as usize].instances.clone();
            let expected: Vec<_> = sources
                .clone()
                .filter(|&draw| eligible(renderer, scene, draw, mask))
                .collect();
            let base = view as u32 * candidates + sources.start;
            let tri = (view * count as usize * 2 + index) * 5;
            let address = &bin.geometry;
            assert_eq!(
                &args[tri..tri + 5],
                &[
                    address.triangles.end - address.triangles.start,
                    expected.len() as u32,
                    address.triangles.start,
                    0,
                    base
                ]
            );
            let edge = tri + count as usize * 5;
            assert_eq!(
                &args[edge..edge + 5],
                &[
                    address.edges.end - address.edges.start,
                    expected.len() as u32,
                    address.edges.start,
                    0,
                    base
                ]
            );
            assert_eq!(
                &visible[base as usize..base as usize + expected.len()],
                expected
            );
        }
    }
}

pub(super) fn verify_lod(
    context: &Arc<GpuContext>,
    renderer: &WgpuCanvasRenderer,
    scene: &CanvasSceneSnapshot,
    mask: u32,
    label: &str,
) {
    let lod = renderer.scene.lod.as_ref().unwrap();
    let [selected, visible, args] = lod.test_outputs();
    let selected = fixture::words(context, selected, &format!("{label}-selected"));
    let visible = fixture::words(context, visible, &format!("{label}-visible"));
    let args = fixture::words(context, args, &format!("{label}-args"));
    let history = fixture::words(context, lod.test_history(), &format!("{label}-history"));
    let (parameters, stride) = lod.test_history_params();
    let params = fixture::words(context, parameters, &format!("{label}-params"));
    let mesh = &renderer.scene.mesh;
    let sources = mesh.lod.sources.len();
    let bins = &mesh.lod.bins;
    for view in 0..2usize {
        assert!(renderer.scene.lod_active_views[view]);
        assert_eq!(
            params[view * stride as usize / 4 + 46],
            mask,
            "224B真实mask lane"
        );
        let slot = params[view * stride as usize / 4 + 52] as usize;
        for draw in 0..sources {
            let id = mesh.instance_objects[draw].as_deref().unwrap();
            let expected = if eligible(renderer, scene, draw as u32, mask) && id == "far" {
                1
            } else {
                0
            };
            assert_eq!(
                selected[view * sources + draw],
                expected,
                "{label} view{view} {id}"
            );
            if !eligible(renderer, scene, draw as u32, mask) {
                let row = (slot * sources + draw) * 8;
                assert_eq!(&history[row..row + 8], &[0; 8], "隐藏源必须清历史");
            }
        }
        let mut previous = None;
        let mut first = 0;
        let mut end = 0;
        for (index, bin) in bins.iter().enumerate() {
            let owner = (bin.base_batch, bin.level);
            if previous != Some(owner) {
                first = end;
                end = first + bin.sources.end - bin.sources.start;
                previous = Some(owner);
            }
            let expected: Vec<_> = bin
                .sources
                .clone()
                .filter(|&draw| {
                    let id = mesh.instance_objects[draw as usize].as_deref().unwrap();
                    eligible(renderer, scene, draw, mask) && bin.level == u32::from(id == "far")
                })
                .collect();
            let base = view as u32 * lod.candidate_count() + first;
            let tri = (view * bins.len() * 2 + index) * 5;
            let address = &bin.geometry;
            assert_eq!(
                &args[tri..tri + 5],
                &[
                    address.triangles.end - address.triangles.start,
                    expected.len() as u32,
                    address.triangles.start,
                    0,
                    base
                ]
            );
            let edge = tri + bins.len() * 5;
            assert_eq!(
                &args[edge..edge + 5],
                &[
                    address.edges.end - address.edges.start,
                    expected.len() as u32,
                    address.edges.start,
                    0,
                    base
                ]
            );
            assert_eq!(
                &visible[base as usize..base as usize + expected.len()],
                expected
            );
        }
        assert_eq!(end, lod.candidate_count());
    }
}
