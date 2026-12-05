//! 独立来源资格集合/真实主图深度对照；不复制Shader投影当保守包围证明。
use super::*;

fn draws(renderer: &WgpuCanvasRenderer, ids: &BTreeSet<String>) -> BTreeSet<u32> {
    renderer
        .scene
        .mesh
        .instance_objects
        .iter()
        .enumerate()
        .filter_map(|(i, id)| id.as_ref().filter(|id| ids.contains(*id)).map(|_| i as u32))
        .collect()
}

pub(super) fn selection(
    result: &capture::Capture,
    renderer: &WgpuCanvasRenderer,
    snapshot: &CanvasSceneSnapshot,
    rejected: &BTreeSet<String>,
) {
    let source = draws(renderer, &fixture::source_ids(snapshot, false));
    // 公共set保留合法交互来源；编辑保护只在各view的Depth入口执行。
    let mut allowed = fixture::source_ids(snapshot, false);
    for id in rejected {
        allowed.remove(id);
    }
    let expected = draws(renderer, &allowed);
    let Some(raw) = &result.catalog else {
        assert!(source.is_empty());
        return;
    };
    let candidates = raw[0].as_chunks::<2>().0;
    let bins = raw[1].as_chunks::<8>().0;
    let args = raw[3].as_chunks::<5>().0;
    assert_eq!(
        candidates.iter().map(|r| r[0]).collect::<BTreeSet<_>>(),
        source,
        "CPU有界来源资格与实际目录"
    );
    assert_eq!(candidates.len(), source.len(), "目录drawref不可重复");
    assert_eq!(bins.len(), args.len());
    let mut actual = BTreeSet::new();
    for (i, (bin, arg)) in bins.iter().zip(args).enumerate() {
        let source_rows: Vec<_> = candidates
            .iter()
            .filter(|r| r[1] == bin[7])
            .map(|r| r[0])
            .collect();
        assert_eq!(source_rows.len(), bin[1] as usize);
        let first = *source_rows.first().unwrap();
        let (owner, batch) = renderer
            .scene
            .mesh
            .batches
            .iter()
            .enumerate()
            .find(|(_, b)| b.instances.contains(&first))
            .unwrap();
        // reserved只表示canonical bin；页号来自同版CPU物理目录，不能当成全局IB地址。
        assert!(bin[7] <= i as u32);
        let span = &renderer.scene.mesh.base_fragments[owner];
        let physical = span.start + i as u32 - bin[7];
        assert!(span.contains(&physical));
        let geometry = &renderer.scene.mesh.base_bins[physical as usize].geometry;
        let page = &renderer.scene.mesh.geometry_pages[geometry.page.0 as usize];
        assert!(geometry.triangles.end as usize <= page.indices.len());
        assert_eq!(
            [bin[2], bin[3], bin[5], bin[6]],
            [
                geometry.triangles.start,
                geometry.triangles.end - geometry.triangles.start,
                u32::from(batch.mirrored),
                u32::from(batch.double_sided)
            ],
            "bin{i}必须引用真实主图几何/光栅分类"
        );
        assert!(source_rows
            .iter()
            .all(|draw| batch.instances.contains(draw)));
        assert_eq!([arg[0], arg[2], arg[3], arg[4]], [bin[3], bin[2], 0, 0]);
        assert!(arg[1] <= bin[1]);
        assert_eq!(
            arg[1], args[bin[7] as usize][1],
            "物理别名必须fanout同canonical计数"
        );
        let start = bin[4] as usize;
        let rows = &raw[2][start..start + arg[1] as usize];
        let selected: BTreeSet<_> = rows.iter().copied().collect();
        assert_eq!(selected.len(), rows.len(), "bin{i} atomic输出必须唯一");
        let expected_bin: BTreeSet<_> = candidates
            .iter()
            .filter(|r| r[1] == bin[7] && expected.contains(&r[0]))
            .map(|r| r[0])
            .collect();
        assert_eq!(selected, expected_bin, "bin{i}实际GPU筛选集合");
        if i as u32 == bin[7] {
            for draw in selected {
                assert!(actual.insert(draw), "不同逻辑owner不可重复提交同drawref");
            }
        }
    }
    assert_eq!(actual, expected, "GPU最终集合，只校核资格不宣称遮挡剔除");
}

pub(super) fn pyramid(view: &capture::ViewPixels) -> Vec<Vec<u32>> {
    let mut levels = vec![view
        .depth
        .iter()
        .map(|&v| {
            let d = f32::from_bits(v);
            if (f32::MIN_POSITIVE..=1.0).contains(&d) {
                v
            } else {
                0
            }
        })
        .collect::<Vec<_>>()];
    for level in 1..view.mips.len() {
        let [sw, sh] = view.mips[level - 1];
        let [w, h] = view.mips[level];
        let mut next = Vec::with_capacity((w * h) as usize);
        // odd轴每个输出三child，相邻重叠；这里只验证Reverse-Z min执行，未证明query footprint。
        for y in 0..h {
            for x in 0..w {
                let mut lower = 1.0_f32;
                for dy in 0..if sh > 1 && sh % 2 == 1 { 3 } else { 2 } {
                    for dx in 0..if sw > 1 && sw % 2 == 1 { 3 } else { 2 } {
                        let index =
                            ((2 * y + dy).min(sh - 1) * sw + (2 * x + dx).min(sw - 1)) as usize;
                        lower = lower.min(f32::from_bits(levels[level - 1][index]));
                    }
                }
                next.push(lower.to_bits());
            }
        }
        levels.push(next);
    }
    levels
}

pub(super) fn views(
    result: &capture::Capture,
    descriptions: &[OcclusionViewDesc],
    compare_main: bool,
) {
    assert_eq!(result.views.len(), descriptions.len());
    for view in &result.views {
        assert_eq!(
            view.levels,
            pyramid(view),
            "slot{} 全actual NPOT mips",
            view.slot
        );
        let desc = descriptions.iter().find(|v| v.slot == view.slot).unwrap();
        let [x, y, w, h] = desc.rect;
        let width = view.extent[0];
        for py in 0..view.extent[1] {
            for px in 0..width {
                let i = (py * width + px) as usize;
                let inside = px >= x && px < x + w && py >= y && py < y + h;
                if !inside {
                    assert_eq!(
                        view.depth[i],
                        0.0_f32.to_bits(),
                        "slot{} viewport外",
                        view.slot
                    );
                } else if compare_main {
                    assert_eq!(
                        view.depth[i],
                        result.reference.as_ref().unwrap()[i],
                        "slot{} 主图depth",
                        view.slot
                    );
                }
            }
        }
    }
    assert_eq!(result.work.upload_bytes, 0);
    assert!(result.work.pyramid.iter().all(|&n| n > 0));
}
