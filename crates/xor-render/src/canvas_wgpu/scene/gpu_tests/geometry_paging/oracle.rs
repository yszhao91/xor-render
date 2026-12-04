//! 依据原作者来源与同版物理地址核对20B参数；分页别名不增加业务候选。
use super::*;
use std::collections::BTreeSet;

pub(super) fn visibility(ctx: &Arc<GpuContext>, renderer: &WgpuCanvasRenderer, label: &str) {
    let (arguments, list, bin_count, candidates) =
        renderer.scene.visibility.as_ref().unwrap().test_outputs();
    let args = observation::words(ctx, arguments, &format!("{label}-visibility-args"));
    let visible = observation::words(ctx, list, &format!("{label}-visibility-visible"));
    let mesh = &renderer.scene.mesh;
    assert_eq!(bin_count as usize, mesh.base_bins.len());
    assert_eq!(
        candidates as usize,
        mesh.instances.len(),
        "物理片段不复制原drawref"
    );
    for view in 0..2_u32 {
        for (bin, row) in mesh.base_bins.iter().enumerate() {
            let batch = &mesh.batches[row.base_batch as usize];
            let source: Vec<_> = batch.instances.clone().collect();
            let first = view * candidates + batch.instances.start;
            command(
                &args,
                view as usize,
                bin,
                bin_count as usize,
                &row.geometry,
                &source,
                first,
            );
            assert_eq!(
                &visible[first as usize..first as usize + source.len()],
                source
            );
        }
    }
}

pub(super) fn lod(ctx: &Arc<GpuContext>, renderer: &WgpuCanvasRenderer, label: &str) {
    let state = renderer.scene.lod.as_ref().unwrap();
    let [selection, list, arguments] = state.test_outputs();
    let selected = observation::words(ctx, selection, &format!("{label}-lod-selected"));
    let visible = observation::words(ctx, list, &format!("{label}-lod-visible"));
    let args = observation::words(ctx, arguments, &format!("{label}-lod-args"));
    let mesh = &renderer.scene.mesh;
    let expected = [0_u32, 1, 0, 0, 0];
    assert_eq!(
        mesh.instance_objects
            .iter()
            .map(|id| id.as_deref().unwrap())
            .collect::<Vec<_>>(),
        ["near", "far", "cube", "sphere", "plane"]
    );
    assert_eq!(mesh.lod.sources.len(), expected.len());
    assert_eq!(
        state.candidate_count(),
        7,
        "near/far两层加三原始来源，不能按物理页复制"
    );
    assert_eq!(state.bin_count() as usize, mesh.lod.bins.len());
    for view in 0..2_usize {
        assert!(renderer.scene.lod_active_views[view]);
        assert_eq!(
            &selected[view * expected.len()..(view + 1) * expected.len()],
            expected
        );
        let mut previous = None;
        let (mut first, mut end) = (0_u32, 0_u32);
        for (index, bin) in mesh.lod.bins.iter().enumerate() {
            if previous != Some((bin.base_batch, bin.level)) {
                first = end;
                end += bin.sources.end - bin.sources.start;
                previous = Some((bin.base_batch, bin.level));
            }
            let source: Vec<_> = bin
                .sources
                .clone()
                .filter(|&draw| expected[draw as usize] == bin.level)
                .collect();
            let base = view as u32 * 7 + first;
            command(
                &args,
                view,
                index,
                mesh.lod.bins.len(),
                &bin.geometry,
                &source,
                base,
            );
            assert_eq!(
                &visible[base as usize..base as usize + source.len()],
                source
            );
        }
        assert_eq!(end, 7);
    }
    assert!(!renderer.scene.lod_active_views[2], "CAD保留原作者有序来源");
}

fn command(
    args: &[u32],
    view: usize,
    bin: usize,
    count: usize,
    geometry: &super::super::super::mesh::GeometryDrawAddress,
    source: &[u32],
    first: u32,
) {
    let offset = (view * count * 2 + bin) * 5;
    assert_eq!(
        &args[offset..offset + 5],
        [
            geometry.triangles.end - geometry.triangles.start,
            source.len() as u32,
            geometry.triangles.start,
            0,
            first
        ]
    );
    let offset = offset + count * 5;
    assert_eq!(
        &args[offset..offset + 5],
        [
            geometry.edges.end - geometry.edges.start,
            source.len() as u32,
            geometry.edges.start,
            0,
            first
        ]
    );
}

pub(super) fn m1(ctx: &Arc<GpuContext>, renderer: &WgpuCanvasRenderer, label: &str) -> Vec<u32> {
    m1_sources(
        ctx,
        renderer,
        label,
        &["ordered-a0", "ordered-a1", "plane"],
        3,
        78 * fixture::views().len() as u64,
    )
}

/// 独立具名来源期望复用原完整页/20B参数回读；不按actual选择结果构造expected。
pub(super) fn m1_sources(
    ctx: &Arc<GpuContext>,
    renderer: &WgpuCanvasRenderer,
    label: &str,
    expected_ids: &[&str],
    candidate_count: usize,
    index_work_bound: u64,
) -> Vec<u32> {
    let owners = renderer.scene.occlusion.test_catalog_buffers().unwrap();
    let raw: Vec<_> = owners
        .iter()
        .enumerate()
        .map(|(index, (buffer, lease))| {
            assert_eq!(buffer.size(), lease.bytes());
            observation::words(ctx, buffer, &format!("{label}-m1-buffer{index}"))
        })
        .collect();
    let mesh = &renderer.scene.mesh;
    let candidates = raw[0].as_chunks::<2>().0;
    let bins = raw[1].as_chunks::<8>().0;
    let args = raw[3].as_chunks::<5>().0;
    assert_eq!(
        candidates.len(),
        candidate_count,
        "独立原输入每来源各一次，物理页不得复制业务候选"
    );
    assert_eq!(
        candidates
            .iter()
            .map(|row| row[0])
            .collect::<BTreeSet<_>>()
            .len(),
        candidate_count
    );
    let selected_ids: BTreeSet<_> = expected_ids.iter().copied().collect();
    let expected: BTreeSet<_> = mesh
        .instance_objects
        .iter()
        .enumerate()
        .filter_map(|(draw, id)| {
            id.as_deref()
                .filter(|id| selected_ids.contains(id))
                .map(|_| draw as u32)
        })
        .collect();
    assert_eq!(
        expected.len(),
        expected_ids.len(),
        "具名期望必须逐一命中真实来源"
    );
    let mut unique = BTreeSet::new();
    for (index, (bin, arg)) in bins.iter().zip(args).enumerate() {
        let canonical = bin[7] as usize;
        assert!(canonical <= index && bins[canonical][7] as usize == canonical);
        assert_eq!(
            [bin[0], bin[1], bin[4]],
            [bins[canonical][0], bins[canonical][1], bins[canonical][4]]
        );
        assert_eq!([arg[0], arg[2], arg[3], arg[4]], [bin[3], bin[2], 0, 0]);
        assert_eq!(
            arg[1], args[canonical][1],
            "真实finalize把canonical计数fanout给所有页"
        );
        let sources: Vec<_> = candidates
            .iter()
            .filter(|row| row[1] == bin[7])
            .map(|row| row[0])
            .collect();
        assert_eq!(sources.len(), bin[1] as usize);
        let (owner, batch) = mesh
            .batches
            .iter()
            .enumerate()
            .find(|(_, b)| b.instances.contains(&sources[0]))
            .unwrap();
        let span = &mesh.base_fragments[owner];
        let address = &mesh.base_bins[(span.start as usize) + index - canonical].geometry;
        assert_eq!(
            [bin[2], bin[3]],
            [
                address.triangles.start,
                address.triangles.end - address.triangles.start
            ]
        );
        assert!(
            address.triangles.end as usize
                <= mesh.geometry_pages[address.page.0 as usize].indices.len()
        );
        assert_eq!(
            [bin[5], bin[6]],
            [u32::from(batch.mirrored), u32::from(batch.double_sided)]
        );
        let offset = bin[4] as usize;
        let actual: BTreeSet<_> = raw[2][offset..offset + arg[1] as usize]
            .iter()
            .copied()
            .collect();
        let expected_bin: BTreeSet<_> = sources
            .into_iter()
            .filter(|draw| expected.contains(draw))
            .collect();
        assert_eq!(actual, expected_bin);
        if canonical == index {
            for draw in actual {
                assert!(unique.insert(draw));
            }
        }
    }
    assert_eq!(unique, expected);
    assert_eq!(
        renderer.scene.occlusion.stats().seed_index_work_bound,
        index_work_bound,
        "每view按独立原逻辑index工作量，不能按物理片段累计"
    );
    raw[2].clone()
}
