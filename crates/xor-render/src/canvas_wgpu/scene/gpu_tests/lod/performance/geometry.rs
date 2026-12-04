//! 实际Args/selected/visible回读；提交三角数来自GPU参数，VB/IB容量来自真实句柄。
use super::*;

#[derive(serde::Serialize)]
pub(super) struct Facts {
    pub sources: Vec<String>,
    pub bins: Vec<[u32; 8]>,
    pub selected: Vec<u32>,
    pub visible: Vec<u32>,
    pub args: Vec<u32>,
    pub candidate_count: u32,
    pub output_capacity_bytes: [u64; 3],
    pub vertex_capacity_bytes: u64,
    pub index_capacity_bytes: u64,
    pub cpu_used_vertex_bytes: u64,
    pub cpu_used_index_bytes: u64,
    pub lod_capacity_bytes: u64,
    pub submitted_indices: u64,
    pub submitted_triangles: u64,
    pub index_fetch_bytes_proxy: u64,
}

pub(super) fn capture(
    renderer: &WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    lod_enabled: bool,
    label: &str,
) -> Result<Facts, String> {
    let mesh = &renderer.scene.mesh;
    let sources: Option<Vec<_>> = mesh.instance_objects.iter().cloned().collect();
    let sources = sources.ok_or("本场景不得包含Gizmo/无来源draw")?;
    let read = |buffer: &wgpu::Buffer, words: usize| {
        visibility::read_buffer(device, queue, buffer, 0, words as u64 * 4)
    };
    let (selected, visible, args, bins, candidate_count, capacities, lod_capacity) = if lod_enabled
    {
        let lod = renderer.scene.lod.as_ref().ok_or("实际LOD目录缺失")?;
        let outputs = lod.test_outputs();
        let mut first = 0_u32;
        let mut end = 0;
        let mut previous = None;
        let bins: Vec<_> = mesh
            .lod
            .bins
            .iter()
            .map(|bin| {
                let owner = (bin.base_batch, bin.level);
                if previous != Some(owner) {
                    first = end;
                    end = first + bin.sources.end - bin.sources.start;
                    previous = Some(owner);
                }
                [
                    first,
                    end,
                    bin.geometry.triangles.start,
                    bin.geometry.triangles.end - bin.geometry.triangles.start,
                    bin.geometry.edges.start,
                    bin.geometry.edges.end - bin.geometry.edges.start,
                    bin.sources.start,
                    bin.level,
                ]
            })
            .collect();
        (
            read(outputs[0], sources.len()),
            read(outputs[1], end as usize),
            read(outputs[2], bins.len() * 10),
            bins,
            end,
            [outputs[0].size(), outputs[1].size(), outputs[2].size()],
            lod.capacity_bytes,
        )
    } else {
        let visibility = renderer
            .scene
            .visibility
            .as_ref()
            .ok_or("实际GPU可见性缺失")?;
        let (args, visible, bins, candidates) = visibility.test_outputs();
        let catalog: Vec<_> = mesh
            .base_bins
            .iter()
            .map(|row| {
                let sources = &mesh.batches[row.base_batch as usize].instances;
                [
                    sources.start,
                    sources.end,
                    row.geometry.triangles.start,
                    row.geometry.triangles.end - row.geometry.triangles.start,
                    row.geometry.edges.start,
                    row.geometry.edges.end - row.geometry.edges.start,
                    sources.start,
                    0,
                ]
            })
            .collect();
        if bins as usize != catalog.len() || candidates as usize != sources.len() {
            return Err("实际visibility目录与本帧mesh不匹配".into());
        }
        (
            Vec::new(),
            read(visible, candidates as usize),
            read(args, bins as usize * 10),
            catalog,
            candidates,
            [0, visible.size(), args.size()],
            0,
        )
    };
    let submitted_indices = bins
        .iter()
        .enumerate()
        .map(|(bin, _)| u64::from(args[bin * 5]) * u64::from(args[bin * 5 + 1]))
        .sum::<u64>();
    let facts = Facts {
        sources,
        bins,
        selected,
        visible,
        args,
        candidate_count,
        output_capacity_bytes: capacities,
        vertex_capacity_bytes: renderer.scene.geometry_pages.memory().vertex_capacity_bytes,
        index_capacity_bytes: renderer.scene.geometry_pages.memory().index_capacity_bytes,
        cpu_used_vertex_bytes: std::mem::size_of_val(mesh.vertices.as_slice()) as u64,
        cpu_used_index_bytes: std::mem::size_of_val(mesh.indices.as_slice()) as u64,
        lod_capacity_bytes: lod_capacity,
        submitted_indices,
        submitted_triangles: submitted_indices / 3,
        index_fetch_bytes_proxy: submitted_indices * 4,
    };
    // 只回读view0已执行且初始化的范围；另外记录整个Buffer实际容量，二者不可混同。
    for (kind, words) in [
        ("selected", &facts.selected),
        ("visible", &facts.visible),
        ("args", &facts.args),
    ] {
        if !words.is_empty() {
            image::save(
                &format!("{label}-{kind}"),
                "u32",
                bytemuck::cast_slice(words),
            );
        }
    }
    image::save(
        &format!("{label}-geometry"),
        "json",
        &serde_json::to_vec_pretty(&facts).unwrap(),
    );
    Ok(facts)
}

pub(super) fn check(facts: &Facts, case: model::Case, lod: bool) -> Vec<String> {
    let mut failures = Vec::new();
    if facts.sources.len() != case.sources as usize {
        failures.push("source draw数不符".into());
    }
    let source = |draw: u32| {
        facts
            .sources
            .get(draw as usize)
            .and_then(|s| s.strip_prefix("p-"))
            .and_then(|s| s.parse::<u32>().ok())
    };
    let mut ids: Vec<_> = facts
        .sources
        .iter()
        .filter_map(|s| s.strip_prefix("p-").and_then(|s| s.parse::<u32>().ok()))
        .collect();
    ids.sort_unstable();
    if ids != (0..case.sources).collect::<Vec<_>>() {
        failures.push("来源身份缺失/重复/越界".into());
    }
    if lod {
        for (draw, &level) in facts.selected.iter().enumerate() {
            match source(draw as u32) {
                Some(id) if id < case.visible() && level != case.level(id) => failures.push(
                    format!("draw{draw}/source{id}实际level{level}与独立近远界不符"),
                ),
                Some(_) if level <= 1 => {}
                _ => failures.push(format!("draw{draw} source/level域无效")),
            }
        }
    }
    let mut visible_total = 0_u64;
    let mut counted = std::collections::HashSet::new();
    for (bin_index, bin) in facts.bins.iter().enumerate() {
        let expected: Vec<_> = (bin[6]..bin[6] + bin[1] - bin[0])
            .filter(|draw| {
                source(*draw)
                    .is_some_and(|id| id < case.visible() && (!lod || case.level(id) == bin[7]))
            })
            .collect();
        let offset = bin_index * 5;
        let expected_args = [bin[3], expected.len() as u32, bin[2], 0, 0];
        if facts.args.get(offset..offset + 5) != Some(expected_args.as_slice()) {
            failures.push(format!(
                "bin{bin_index}实际triangle Args与源集合/真实范围不符"
            ));
        }
        let edge_offset = offset + facts.bins.len() * 5;
        let expected_edges = [bin[5], expected.len() as u32, bin[4], 0, 0];
        if facts.args.get(edge_offset..edge_offset + 5) != Some(expected_edges.as_slice()) {
            failures.push(format!("bin{bin_index}实际edge Args不符"));
        }
        let first = bin[0] as usize;
        let mut actual = facts
            .visible
            .get(first..first + expected.len())
            .unwrap_or(&[])
            .to_vec();
        actual.sort_unstable();
        if actual != expected {
            failures.push(format!("bin{bin_index}可见源集合缺失/重复/越域"));
        }
        if counted.insert((bin[0], bin[1])) {
            visible_total += u64::from(facts.args[offset + 1]);
        }
    }
    if visible_total != u64::from(case.visible()) {
        failures.push("实际绘制实例总数不符".into());
    }
    let expected_indices = if lod {
        u64::from(case.near()) * u64::from(case.cells * case.cells * 6)
            + u64::from(case.visible() - case.near()) * 6
    } else {
        u64::from(case.visible()) * u64::from(case.cells * case.cells * 6)
    };
    if facts.submitted_indices != expected_indices {
        failures.push("实际提交index计数不符".into());
    }
    failures
}
