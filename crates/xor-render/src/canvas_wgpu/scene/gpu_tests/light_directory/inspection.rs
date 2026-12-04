//! 回读的是生产Tile/Scan/Scatter实际目录；独立按旧XY∩Z及源序验完整消费集合。
use super::*;
pub(super) fn inspect(renderer: &WgpuCanvasRenderer, context: &Arc<GpuContext>) -> [usize; 3] {
    let mut tags = [0; 3];
    for view in &renderer.scene.local_lighting.views {
        let Some(layout) = view.plan.directory else {
            continue;
        };
        let words = super::super::visibility::read_buffer(
            context.device(),
            context.queue(),
            &view.mask,
            0,
            view.mask.size(),
        );
        let mut prefix = 0_usize;
        for cell in 0..layout.cells as usize {
            let tile = cell % layout.tiles as usize;
            let slice = cell / layout.tiles as usize;
            let expected: Vec<u32> = (0..view.plan.words as usize)
                .filter(|&word| {
                    words[tile * view.plan.words as usize + word]
                        & words[(layout.tiles as usize + slice) * view.plan.words as usize + word]
                        != 0
                })
                .map(|w| w as u32)
                .collect();
            let h = layout.header_first as usize + cell * 4;
            let tag = words[h + 2] as usize;
            assert!(tag <= 2);
            tags[tag] += 1;
            let request = if !expected.is_empty() && expected.len() <= layout.sparse_limit as usize
            {
                expected.len()
            } else {
                0
            };
            let expected_tag = if expected.is_empty() {
                2
            } else if request > 0 && prefix + request <= layout.ids_capacity as usize {
                1
            } else {
                0
            };
            assert_eq!(tag, expected_tag, "独立完整Count/Scan容量合同");
            if tag == 1 {
                assert_eq!(words[h] as usize, prefix, "实际多层exclusive Scan+Carry");
                let count = words[h + 1] as usize;
                let offset = words[h] as usize;
                assert_eq!(count, expected.len());
                assert!(offset + count <= layout.ids_capacity as usize);
                let start = layout.ids_first as usize + offset;
                assert_eq!(&words[start..start + count], expected);
            }
            if tag == 2 {
                assert!(expected.is_empty());
            }
            if tag == 0 {
                assert!(!expected.is_empty());
            }
            prefix += request;
        }
    }
    tags
}
pub(super) fn graph(renderer: &WgpuCanvasRenderer, active: bool) {
    let passes = renderer.scene.graph.passes();
    for pass in [
        ProductionPass::LocalLightClusterCount,
        ProductionPass::LocalLightClusterScan,
        ProductionPass::LocalLightClusterScatter,
    ] {
        assert_eq!(passes.contains(&pass), active);
        if active {
            assert!(
                passes.iter().position(|p| *p == pass).unwrap()
                    < passes
                        .iter()
                        .position(|p| *p == ProductionPass::HdrForward)
                        .unwrap()
            );
        }
    }
    assert_eq!(
        renderer
            .scene
            .graph
            .local_light_directory_layout()
            .has_directory(),
        active
    );
}
