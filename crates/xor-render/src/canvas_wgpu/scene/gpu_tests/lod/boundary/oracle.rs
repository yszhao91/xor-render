//! 不复刻选层/扫描；表面来自两个相离闭矩形，原source和手工混层结果是显式oracle。
use super::*;

pub(super) fn geometry(assets: &RenderAssetSnapshot) {
    for mesh in &assets.meshes {
        assert_eq!(mesh.submeshes.len(), 2);
        for (slot, submesh) in mesh.submeshes.iter().enumerate() {
            let [left, right, bottom, top] = fixtures::RECTS[slot].map(f64::from);
            let mut area = 0.0_f64;
            let start = submesh.index_start as usize;
            let end = start + submesh.index_count as usize;
            for triangle in mesh.indices[start..end].as_chunks::<3>().0 {
                let [a, b, c] =
                    triangle.map(|index| mesh.vertices[index as usize].position.map(f64::from));
                for point in [a, b, c] {
                    assert_eq!(point[2], 0.0);
                    assert!(
                        (left..=right).contains(&point[0]) && (bottom..=top).contains(&point[1])
                    );
                }
                // 仅这些固定dyadic坐标的有限乘加：分子/累加整数远小于2^53，精确非长链近似。
                let twice = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                assert!(twice > 0.0);
                area += twice * 0.5;
            }
            assert_eq!(area, (right - left) * (top - bottom));
            assert_eq!(submesh.material_slot, slot as u32);
        }
    }
    // 明确无重叠：两个完整矩形之间有1/4局部单位空隙；距离匹配不能跨槽。
    assert!(fixtures::RECTS[0][1] < fixtures::RECTS[1][0]);
}

pub(super) fn routes(facts: &capture::Facts, view: usize, level_count: usize) {
    assert!(facts.active[view]);
    assert_eq!(facts.sources, ["boundary-whole", "boundary-whole"]);
    let expected = [level_count as u32 - 1, 0];
    assert_eq!(&facts.selected[view * 2..view * 2 + 2], expected);
    assert_eq!(facts.candidate_count as usize, level_count * 2);
    assert_eq!(facts.bins.len(), level_count * 2);
    for (index, bin) in facts.bins.iter().enumerate() {
        let source = (index / level_count) as u32;
        let level = (index % level_count) as u32;
        assert_eq!(
            [bin[0], bin[1], bin[6], bin[7]],
            [index as u32, index as u32 + 1, source, level]
        );
        assert_eq!(bin[3], if level == 0 { 24 } else { 6 });
        assert_eq!(bin[5], if level == 0 { 32 } else { 10 });
        let count = u32::from(expected[source as usize] == level);
        for (edges, index_first, index_count) in [(0, bin[2], bin[3]), (1, bin[4], bin[5])] {
            let offset = (view * facts.bins.len() * 2 + index + edges * facts.bins.len()) * 5;
            assert_eq!(
                &facts.args[offset..offset + 5],
                [index_count, count, index_first, 0, 0]
            );
        }
        if count == 1 {
            let offset = view * facts.candidate_count as usize + index;
            assert_eq!(facts.visible[offset], source);
        }
    }
}

pub(super) fn colors(image: &frame::Capture) {
    let count = |axis: usize| {
        image
            .hdr
            .as_chunks::<8>()
            .0
            .iter()
            .filter(|pixel| {
                let channels = [
                    u16::from_le_bytes([pixel[0], pixel[1]]),
                    u16::from_le_bytes([pixel[2], pixel[3]]),
                    u16::from_le_bytes([pixel[4], pixel[5]]),
                ];
                channels[axis] > 0 && channels[(axis + 1) % 3] == 0 && channels[(axis + 2) % 3] == 0
            })
            .count()
    };
    assert!(
        count(0) > 4 && count(1) > 4,
        "两槽实际非零HDR覆盖不可被空画面/fresh同错掩盖"
    );
}
