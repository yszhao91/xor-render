//! 人工旧bitmap只验证真实GPU容量边界；生产候选及唯一FS另由实际帧图合同验证。
use super::*;
use crate::canvas_wgpu::{
    resource_budget::ResourceBudget,
    scene::light_clusters::{
        ClusterPlan, DirectoryLayout, DirectoryProgram, DirectoryResources, DirectoryStage,
    },
};
pub(super) fn boundaries(context: &Arc<GpuContext>) {
    let limits = context.device().limits();
    let plan = ClusterPlan::new_depth(&limits, 32, 32, 512, u64::MAX, true).unwrap();
    let layout = DirectoryLayout::new(&limits, plan).unwrap();
    assert_eq!(
        (layout.cells, layout.ids_capacity, layout.sparse_limit),
        (32, 128, 8)
    );
    let (budget, seed) = ResourceBudget::with_initial(64 * 1024 * 1024, 0);
    let mut fees = budget
        .reserve(layout.mask_bytes + layout.scratch_bytes + layout.uniform_bytes)
        .unwrap();
    let mask_lease = fees.lease(layout.mask_bytes).unwrap();
    let leases = [
        fees.lease(layout.scratch_bytes).unwrap(),
        fees.lease(layout.uniform_bytes).unwrap(),
    ];
    let mask = context.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("E76 controlled complete XY/Z boundary"),
        size: layout.mask_bytes,
        usage: wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_DST
            | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: true,
    });
    let mut words = vec![0_u32; (layout.mask_bytes / 4) as usize];
    words[..9].fill(1);
    for slice in 0..18 {
        let count = if slice < 16 {
            8
        } else if slice == 16 {
            1
        } else {
            9
        };
        words[16 + slice * 16..16 + slice * 16 + count].fill(1);
    }
    mask.slice(..)
        .get_mapped_range_mut()
        .copy_from_slice(bytemuck::cast_slice(&words));
    mask.unmap();
    let program = DirectoryProgram::new(context.device());
    let resources = DirectoryResources::create(
        context.device(),
        &program,
        layout,
        plan.words,
        &mask,
        leases,
    );
    let mut encoder = context.device().create_command_encoder(&Default::default());
    let mut dispatches = 0;
    for stage in [
        DirectoryStage::Count,
        DirectoryStage::Scan,
        DirectoryStage::Scatter,
    ] {
        dispatches += program
            .encode(&mut encoder, &resources, layout, stage)
            .compute_dispatches;
    }
    assert_eq!(dispatches, 3);
    context.queue().submit([encoder.finish()]);
    let actual = super::super::visibility::read_buffer(
        context.device(),
        context.queue(),
        &mask,
        0,
        mask.size(),
    );
    for cell in 0..32 {
        let header = layout.header_first as usize + cell * 4;
        let expected: Vec<u32> = (0..16)
            .filter(|&word| words[word] & words[16 + cell * 16 + word] != 0)
            .map(|w| w as u32)
            .collect();
        match cell {
            0..=15 => {
                assert_eq!(actual[header..header + 3], [(cell * 8) as u32, 8, 1]);
                let start = layout.ids_first as usize + actual[header] as usize;
                assert_eq!(&actual[start..start + 8], expected);
            }
            16 => {
                assert_eq!(actual[header + 2], 0, "容量只差一个word必须整体Dense");
                assert_eq!(expected.len(), 1);
            }
            17 => {
                assert_eq!(actual[header + 2], 0, "密集cell完整回原word集合");
                assert_eq!(expected.len(), 9);
            }
            _ => assert_eq!(actual[header + 2], 2),
        }
    }
    assert_eq!(
        actual[layout.ids_first as usize + 127],
        7,
        "恰好Q末词已写，不越界截断"
    );
    drop((resources, mask, mask_lease, fees, seed));
    assert_eq!(budget.used_bytes(), 0);
}
