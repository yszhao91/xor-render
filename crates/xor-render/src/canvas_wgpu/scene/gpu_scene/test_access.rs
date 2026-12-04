//! 专项回归向真实表注入失效引用；生产构建不暴露修改内部身份的入口。

use super::*;

impl GpuSceneTables {
    pub(in crate::canvas_wgpu::scene) fn test_interaction_invariants(&self) {
        assert_eq!(self.metadata.values, self.identities.metadata);
        for (draw, reference) in self.references.values.iter().enumerate() {
            let slot = reference.slot as usize;
            assert_eq!(self.transforms.values[slot].normal[1][3], 0.0);
            assert_eq!(
                self.metadata.values[slot].reserved & !7,
                0,
                "绘制 {draw}交互未知位"
            );
        }
    }
    pub(in crate::canvas_wgpu::scene) fn test_material_invariants(&self) {
        let mut counts = vec![0; self.materials.values.len()];
        for reference in &self.references.values {
            counts[reference.material_slot as usize] += 1;
        }
        assert_eq!(counts, self.material_slots.counts);
        assert_eq!(
            counts.iter().filter(|count| **count > 0).count(),
            self.material_slots.keys.len()
        );
        for (signature, slot) in &self.material_slots.keys {
            assert_eq!(
                *signature,
                self.materials.values[*slot as usize].signature()
            );
            assert!(counts[*slot as usize] > 0);
        }
        assert_eq!(
            self.material_slots
                .free
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len(),
            self.material_slots.free.len()
        );
        for slot in &self.material_slots.free {
            assert_eq!(counts[*slot as usize], 0);
        }
    }
    pub(in crate::canvas_wgpu::scene) fn test_material_state(&self) -> (usize, usize, usize, u64) {
        (
            self.materials.values.as_ptr() as usize,
            self.materials.values.len(),
            self.materials.values.capacity(),
            self.materials.capacity,
        )
    }
    pub(in crate::canvas_wgpu::scene) fn test_reference(&self, draw: usize) -> [u32; 4] {
        bytemuck::cast(self.references.values[draw])
    }

    pub(in crate::canvas_wgpu::scene) fn test_write_reference(
        &self,
        queue: &wgpu::Queue,
        draw: usize,
        reference: [u32; 4],
    ) {
        queue.write_buffer(
            &self.references.buffer,
            (draw * 16) as u64,
            bytemuck::bytes_of(&reference),
        );
    }

    pub(in crate::canvas_wgpu::scene) fn test_object_count(&self) -> usize {
        self.identities.keys.len()
    }
}
