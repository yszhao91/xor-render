//! 缓存真实models/ref/meta和同版原LOD票据；held A/B不能借后续覆盖的资源身份。
use super::{TerrainPrograms, TerrainVisibility};
use crate::canvas_wgpu::{resource_budget::ResourceLease, scene::visibility::lod::LodInputBuffers};
use std::{num::NonZeroU64, sync::Arc};
#[derive(Clone)]
pub(in crate::canvas_wgpu::scene) struct TerrainBindings {
    pub(super) program: Arc<TerrainPrograms>,
    pub(super) groups: [wgpu::BindGroup; 5],
    buffers: [wgpu::Buffer; 7],
    pub(super) leases: Arc<[ResourceLease]>,
}
pub(in crate::canvas_wgpu::scene) struct TerrainLodInputs<'a> {
    pub sources: &'a wgpu::Buffer,
    pub errors: &'a wgpu::Buffer,
    pub selected: &'a wgpu::Buffer,
    pub params: &'a wgpu::Buffer,
    pub leases: [&'a ResourceLease; 4],
}
impl TerrainVisibility {
    pub(in crate::canvas_wgpu::scene) fn bind(
        &mut self,
        device: &wgpu::Device,
        program: &Arc<TerrainPrograms>,
        input: LodInputBuffers<'_>,
        lod: TerrainLodInputs<'_>,
    ) -> TerrainBindings {
        let buffers = [
            input.models,
            input.references,
            input.metadata,
            lod.sources,
            lod.errors,
            lod.selected,
            lod.params,
        ];
        let input_leases = || {
            input.leases[..3]
                .iter()
                .copied()
                .chain(lod.leases)
                .chain(self.leases.iter())
        };
        if let Some(old) = &self.bindings {
            if Arc::ptr_eq(program, &old.program)
                && old.buffers.iter().zip(buffers).all(|(a, b)| a == b)
                && old
                    .leases
                    .iter()
                    .zip(input_leases())
                    .all(|(a, b)| a.same_allocation(b))
            {
                return old.clone();
            }
        }
        let leases = input_leases().cloned().collect::<Vec<_>>();
        let patch = &self.buffers[0];
        let a = &self.buffers[1];
        let b = &self.buffers[2];
        let groups = [
            group(
                device,
                &program.layouts[0],
                &[
                    (0, buffers[0]),
                    (1, buffers[1]),
                    (2, buffers[2]),
                    (3, lod.sources),
                    (4, lod.errors),
                    (5, patch),
                    (7, a),
                ],
                lod.params,
            ),
            group(
                device,
                &program.layouts[1],
                &[(5, patch), (6, a), (7, b)],
                lod.params,
            ),
            group(
                device,
                &program.layouts[1],
                &[(5, patch), (6, b), (7, a)],
                lod.params,
            ),
            group(
                device,
                &program.layouts[2],
                &[(5, patch), (6, a), (8, lod.selected)],
                lod.params,
            ),
            group(
                device,
                &program.layouts[2],
                &[(5, patch), (6, b), (8, lod.selected)],
                lod.params,
            ),
        ];
        let result = TerrainBindings {
            program: program.clone(),
            groups,
            buffers: buffers.map(Clone::clone),
            leases: leases.into(),
        };
        self.bindings = Some(result.clone());
        result
    }
}
fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    slots: &[(u32, &wgpu::Buffer)],
    params: &wgpu::Buffer,
) -> wgpu::BindGroup {
    let mut entries = slots
        .iter()
        .map(|&(binding, buffer)| wgpu::BindGroupEntry {
            binding,
            resource: buffer.as_entire_binding(),
        })
        .collect::<Vec<_>>();
    entries.push(wgpu::BindGroupEntry {
        binding: 9,
        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer: params,
            offset: 0,
            size: NonZeroU64::new(224),
        }),
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Xor immutable terrain input version"),
        layout,
        entries: &entries,
    })
}
