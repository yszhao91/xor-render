//! 分批稳定LSD radix和来源CSR；同源叶允许重复，原refit以HashSet去重。
use super::{
    builder::{BuildJob, Phase},
    *,
};
use crate::canvas_wgpu::scene::bounds::SceneBounds;
impl BuildJob {
    /// 返回本帧真正处理的工作项；每项最多固定64字节记录或一个节点。
    pub(super) fn step(
        &mut self,
        current: &SpatialTree,
        bounds: &SceneBounds,
        limit: u32,
        mut mapped: Option<&mut wgpu::BufferViewMut>,
    ) -> u32 {
        let started = web_time::Instant::now();
        let mut work = 0;
        while work < limit && !self.ready() {
            let i = self.at;
            match self.phase {
                Phase::Draws => {
                    if i == self.draw_count {
                        self.next(Phase::Nodes);
                        continue;
                    }
                    self.a.push([0; 2]);
                    self.b.push([0; 2]);
                    self.tree.permutation.push(0);
                    self.tree.draw_sources.push(current.draw_sources[i]);
                    self.tree.source_leaves.push(0);
                }
                Phase::Nodes => {
                    if i == self.leaf_base * 2 {
                        self.next(Phase::Offsets);
                        continue;
                    }
                    self.tree.nodes.push(SpatialNode::default());
                }
                Phase::Offsets => {
                    if i == self.source_count + 1 {
                        self.next(Phase::Gather);
                        continue;
                    }
                    self.tree.source_offsets.push(0);
                    self.cursors.push(0);
                }
                Phase::Gather => {
                    if i == self.draw_count {
                        self.next(Phase::Reset);
                        continue;
                    }
                    let source = self.tree.draw_sources[i];
                    let bound = (source != u32::MAX)
                        .then(|| bounds.world_at(source as usize))
                        .flatten();
                    self.a[i] = [spatial::morton(bound, bounds.root()), i as u32];
                    if source != u32::MAX {
                        self.tree.source_offsets[source as usize + 1] += 1;
                    }
                }
                Phase::Reset => {
                    if i == 256 {
                        self.next(Phase::Histogram);
                        continue;
                    }
                    self.histogram[i] = 0;
                }
                Phase::Histogram => {
                    if i == self.draw_count {
                        self.running = 0;
                        self.next(Phase::Prefix);
                        continue;
                    }
                    self.histogram[((self.a[i][0] >> (self.pass * 8)) & 255) as usize] += 1;
                }
                Phase::Prefix => {
                    if i == 256 {
                        self.next(Phase::Scatter);
                        continue;
                    }
                    let count = self.histogram[i];
                    self.histogram[i] = self.running;
                    self.running += count;
                }
                Phase::Scatter => {
                    if i == self.draw_count {
                        std::mem::swap(&mut self.a, &mut self.b);
                        self.pass += 1;
                        self.next(if self.pass == 4 {
                            Phase::Permutation
                        } else {
                            Phase::Reset
                        });
                        continue;
                    }
                    let bucket = ((self.a[i][0] >> (self.pass * 8)) & 255) as usize;
                    self.b[self.histogram[bucket] as usize] = self.a[i];
                    self.histogram[bucket] += 1;
                }
                Phase::Permutation => {
                    if i == self.draw_count {
                        self.next(Phase::Leaves);
                        continue;
                    }
                    self.tree.permutation[i] = self.a[i][1];
                }
                Phase::Leaves => {
                    if i == self.leaf_base {
                        self.at = self.leaf_base;
                        self.phase = Phase::Parents;
                        continue;
                    }
                    let first = (i * super::super::LEAF_ITEMS).min(self.draw_count);
                    let end = (first + super::super::LEAF_ITEMS).min(self.draw_count);
                    self.tree.nodes[self.leaf_base + i] = spatial::leaf(
                        first as u32,
                        end as u32,
                        std::iter::repeat_n(None, end - first),
                    );
                }
                Phase::Parents => {
                    if i <= 1 {
                        self.next(Phase::Roots);
                        continue;
                    }
                    let index = i - 1;
                    self.tree.nodes[index] = spatial::parent(
                        index,
                        self.tree.nodes[index * 2],
                        self.tree.nodes[index * 2 + 1],
                    );
                    if let Some(m) = mapped.as_deref_mut() {
                        super::gpu::write(
                            m,
                            32 + index * 48,
                            bytemuck::bytes_of(&self.tree.nodes[index]),
                        );
                    }
                    self.at -= 1;
                    work += 1;
                    continue;
                }
                Phase::Roots => {
                    if i == self.root_count {
                        self.running = 0;
                        self.next(Phase::CsrPrefix);
                        continue;
                    }
                    self.tree.roots.push((self.root_base + i) as u32);
                }
                Phase::CsrPrefix => {
                    if i == self.source_count + 1 {
                        self.next(Phase::CsrScatter);
                        continue;
                    }
                    self.running += self.tree.source_offsets[i];
                    self.tree.source_offsets[i] = self.running;
                    self.cursors[i] = self.running;
                }
                Phase::CsrScatter => {
                    if i == self.draw_count {
                        self.tree.source_leaves.truncate(self.running as usize);
                        self.next(Phase::Ready);
                        continue;
                    }
                    let source = self.tree.draw_sources[self.tree.permutation[i] as usize];
                    if source != u32::MAX {
                        let source = source as usize;
                        self.tree.source_leaves[self.cursors[source] as usize] =
                            (self.leaf_base + i / super::super::LEAF_ITEMS) as u32;
                        self.cursors[source] += 1;
                    }
                }
                Phase::Ready => break,
            }
            if let Some(m) = mapped.as_deref_mut() {
                let root_offset = 32 + self.leaf_base * 2 * 48;
                match self.phase {
                    Phase::Nodes => {
                        super::gpu::write(m, 32 + i * 48, bytemuck::bytes_of(&self.tree.nodes[i]))
                    }
                    Phase::Permutation => super::gpu::write(
                        m,
                        root_offset + self.root_count * 4 + i * 4,
                        bytemuck::bytes_of(&self.tree.permutation[i]),
                    ),
                    Phase::Leaves => super::gpu::write(
                        m,
                        32 + (self.leaf_base + i) * 48,
                        bytemuck::bytes_of(&self.tree.nodes[self.leaf_base + i]),
                    ),
                    Phase::Roots => super::gpu::write(
                        m,
                        root_offset + i * 4,
                        bytemuck::bytes_of(&self.tree.roots[i]),
                    ),
                    _ => {}
                }
            }
            self.at += 1;
            work += 1;
        }
        self.tree.build_cpu_ns = self
            .tree
            .build_cpu_ns
            .saturating_add(started.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64);
        work
    }
}
