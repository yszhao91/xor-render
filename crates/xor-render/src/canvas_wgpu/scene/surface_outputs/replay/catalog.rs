//! 在几何冷提交之前核算目录和最坏命令量。使用每个物理片段的独立地址，不能拿作者 ID 当页号。
use super::super::super::{mesh::SceneMesh, SceneRenderer};
use crate::canvas_wgpu::{resource_budget::ResourceLease, CanvasRenderError};

/// 每组最多 64 个相邻三角形。无论三角面积如何，整组时一条，分段时最多八条 20 B 间接命令。
pub(super) const WIDTH: u32 = 64;

/// 一个槽位对应一条命令。位集模式在计数区后追加每条命令的两字实例输入。
#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu::scene::surface_outputs) struct Allocation {
    pub(super) slots: u32,
    pub(super) counter_stride: u64,
    pub(super) header: u64,
    pub(super) scratch: u64,
    pub(super) commands: u64,
}

impl Allocation {
    fn plan(n: u64, spans: bool, l: &wgpu::Limits) -> Option<Self> {
        let slots = if spans { 8 } else { 1 };
        let counter_stride = if spans { 12 } else { 8 };
        if spans
            && (n > u64::from(u32::MAX) / 64 + 1
                || n.div_ceil(64) > u64::from(l.max_compute_workgroups_per_dimension))
        {
            return None;
        }
        let header = counter_stride * n;
        let capacity = n * u64::from(slots);
        let scratch = header + if spans { capacity * 8 } else { 0 };
        let commands = capacity * 20;
        let limit = l.max_buffer_size.min(l.max_storage_buffer_binding_size);
        (capacity <= u64::from(u32::MAX) && scratch.max(commands) <= limit).then_some(Self {
            slots,
            counter_stride,
            header,
            scratch,
            commands,
        })
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Span {
    pub(super) offset: u32,
    pub(super) first: u32,
    pub(super) capacity: u32,
}

pub(in crate::canvas_wgpu::scene::surface_outputs) struct Directory {
    pub(super) spans: Vec<Span>,
    pub(super) lod_start: usize,
    pub(super) uniforms: Vec<u32>,
    pub(super) groups: Vec<[u32; 4]>,
}

impl Directory {
    fn new() -> Self {
        Self {
            spans: Vec::new(),
            lod_start: 0,
            uniforms: Vec::new(),
            groups: Vec::new(),
        }
    }

    fn append(
        &mut self,
        range: std::ops::Range<u32>,
        instances: std::ops::Range<u32>,
        alignment: usize,
        limit: u64,
    ) -> Option<()> {
        let indices = range.end.checked_sub(range.start)?;
        if !indices.is_multiple_of(3) || indices == 0 || instances.is_empty() {
            return None;
        }
        let per = (indices / 3).div_ceil(WIDTH);
        let first = u32::try_from(self.groups.len()).ok()?;
        let capacity = per.checked_mul(instances.end - instances.start)?;
        let total = u64::from(first.checked_add(capacity)?);
        let offset = u32::try_from(self.uniforms.len().checked_mul(4)?).ok()?;
        let bytes = u64::from(offset).checked_add(alignment as u64)?;
        if total * 20 > limit || bytes > limit {
            return None;
        }
        self.spans.push(Span {
            offset,
            first,
            capacity,
        });
        self.uniforms.extend([instances.start, per, first, WIDTH]);
        self.uniforms.resize(bytes as usize / 4, 0);
        self.groups.try_reserve(capacity as usize).ok()?;
        for draw in instances {
            for j in 0..per {
                let i = j * (3 * WIDTH);
                self.groups
                    .push([range.start + i, (indices - i).min(3 * WIDTH), draw, first]);
            }
        }
        Some(())
    }

    fn describe(mesh: &SceneMesh, l: &wgpu::Limits, lod: bool) -> Option<Self> {
        let mut table = Self::new();
        let limit = l.max_buffer_size.min(l.max_storage_buffer_binding_size);
        let alignment = (l.min_uniform_buffer_offset_alignment as usize).max(16);
        let base = mesh
            .base_bins
            .iter()
            .map(|b| (b.base_batch, &b.geometry, false));
        let levels = mesh
            .lod
            .bins
            .iter()
            .take(if lod { mesh.lod.bins.len() } else { 0 })
            .map(|b| {
                (
                    b.base_batch,
                    &b.geometry,
                    b.terrain_choice_offset().is_some(),
                )
            });
        table.lod_start = mesh.base_bins.len();
        for (batch, geometry, terrain) in base.chain(levels) {
            let batch = &mesh.batches[batch as usize];
            if terrain
                || !batch.opaque_wind_depth()
                || geometry.triangles.is_empty()
                || batch.instances.is_empty()
                || mesh.geometry_pages[geometry.page.0 as usize]
                    .source_vertices
                    .is_some()
            {
                table.spans.push(Span::default());
                continue;
            }
            table.append(
                geometry.triangles.clone(),
                batch.instances.clone(),
                alignment,
                limit,
            )?;
        }
        (!table.groups.is_empty()).then_some(table)
    }
}

pub(in crate::canvas_wgpu::scene::surface_outputs) enum Update {
    Drop,
    Keep,
    Install(Box<Directory>, Allocation, ResourceLease),
}
impl Update {
    pub(in crate::canvas_wgpu::scene::surface_outputs) fn plan(
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        mesh: &SceneMesh,
        changed: bool,
        active: bool,
    ) -> Result<Self, CanvasRenderError> {
        if !active
            || mesh.wind_recipes.is_empty()
            || !renderer
                .pipelines
                .split
                .as_ref()
                .is_some_and(|p| p.replay.is_some())
        {
            return Ok(Self::Drop);
        }
        if !changed && renderer.surface_outputs.replay.is_some() {
            return Ok(Self::Keep);
        }
        let Some(directory) = Directory::describe(mesh, &device.limits(), renderer.lod_enabled)
        else {
            // 合法但无法以一个 u32 目录表示的输入继续走原有完整材质管线。
            return Ok(Self::Drop);
        };
        let kernel = renderer
            .pipelines
            .split
            .as_ref()
            .unwrap()
            .replay
            .as_ref()
            .unwrap();
        let n = directory.groups.len() as u64;
        let Some(a) = Allocation::plan(n, kernel.emit.is_some(), &device.limits()) else {
            return Ok(Self::Drop);
        };
        let bytes = directory.uniforms.len() as u64 * 4 + n * 16 + a.scratch + a.commands;
        let lease = renderer
            .visibility_budget
            .reserve(bytes)
            .and_then(|mut r| r.lease(bytes))
            .map_err(|e| {
                super::super::planning::budget_error(e, bytes, "风动可见组目录与间接命令")
            })?;
        Ok(Self::Install(Box::new(directory), a, lease))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allocation_checks_worst_case_spans_and_dispatch_limits() {
        let mut limits = wgpu::Limits::default();
        let a = Allocation::plan(167895, true, &limits).unwrap();
        assert_eq!(a.scratch + a.commands + 167895 * 16, 167895 * 252);
        limits.max_compute_workgroups_per_dimension = 1;
        assert!(Allocation::plan(65, true, &limits).is_none());
        assert!(Allocation::plan(65, false, &limits).is_some());
        limits.max_storage_buffer_binding_size = 159;
        assert!(Allocation::plan(1, true, &limits).is_none());
    }

    #[test]
    fn material_pages_and_lods_never_alias_local_primitive_zero() {
        let mut d = Directory::new();
        d.append(3..201, 7..9, 256, 65536).unwrap();
        d.lod_start = d.spans.len();
        d.append(0..3, 7..8, 256, 65536).unwrap();
        assert_eq!(
            d.groups,
            [
                [3, 192, 7, 0],
                [195, 6, 7, 0],
                [3, 192, 8, 0],
                [195, 6, 8, 0],
                [0, 3, 7, 4]
            ]
        );
        assert_eq!(&d.uniforms[64..68], &[7, 1, 4, 64]);
        assert_eq!(d.spans[d.lod_start].offset, 256);
        assert_eq!(d.spans[0].capacity, 4);
        assert!(d.append(0..4, 0..1, 256, 65536).is_none());
        assert!(d.append(0..u32::MAX, 0..u32::MAX, 256, 65536).is_none());
        assert!(d.append(0..3, 0..2, 256, 100).is_none());
    }
}
