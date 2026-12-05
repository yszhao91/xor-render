//! 从真实selected与patch Buffer核对全邻接/模板码；不只读capability。
use super::*;
mod arguments;
pub(super) fn levels(
    actual: &WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    label: &str,
    expected: [u32; 4],
) {
    selection(actual, context, label, [expected, [0; 4]]);
}
pub(super) fn selection(
    actual: &WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    label: &str,
    expected: [[u32; 4]; 2],
) {
    let lod = actual.scene.lod.as_ref().unwrap();
    let words = read::words(context, lod.test_outputs()[0], &format!("{label}-selected"));
    let count = actual.scene.mesh.instances.len();
    assert_eq!(count, 4);
    let owners = lod.terrain.as_ref().unwrap().test_owners();
    let patches = read::words(context, &owners[0].0, &format!("{label}-patches"));
    let rows = patches.as_chunks::<16>().0;
    for (slot, expected) in expected.iter().enumerate() {
        for row in rows {
            let draw = row[0] as usize;
            let choice = words[slot * count + draw];
            let level = choice / 16;
            assert_eq!(
                level, expected[draw],
                "必须实际执行最多L轮传播，不能跳过GPU邻接"
            );
            let mut mask = 0;
            for (edge, neighbor) in row[4..8].iter().enumerate() {
                if *neighbor != u32::MAX {
                    let other_draw = rows[*neighbor as usize][0] as usize;
                    let other = words[slot * count + other_draw] / 16;
                    assert!(level.abs_diff(other) <= 1);
                    if other < level {
                        mask |= 1 << edge;
                    }
                }
            }
            assert_eq!(
                choice % 16,
                if level == 0 { 0 } else { mask },
                "coarse真实seam码须匹配该view的finer邻接"
            );
        }
    }
    let args = read::words(context, lod.test_outputs()[2], &format!("{label}-args"));
    arguments::compare(actual, &words, &args, expected.len());
    assert!(actual.scene.graph.terrain_layout().enabled());
}
pub(super) fn actor(image: &capture::Capture, views: &[RenderCanvasRequest]) {
    let rect = views[1].rect;
    let mut covered = 0;
    for y in rect.y..rect.y + rect.height {
        for x in rect.x..rect.x + rect.width {
            let index = (y * 64 + x) as usize;
            let token = image.id(index);
            if token > 0 {
                covered += 1;
                assert_eq!(image.lookup[token as usize], "terrain-actor");
                assert!(image.depth(index) > 0.);
            }
        }
    }
    assert!(covered > 100, "原Actor公开ID必须由真实Surface覆盖产生");
    assert!(
        image
            .lookup
            .iter()
            .all(|id| id.is_empty() || id == "terrain-actor"),
        "不能公开chunk伪身份"
    );
}
