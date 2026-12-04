//! 参数内容去重与持久槽位；保留未变行、复用已无引用行，避免编辑拖动无限增长。

use super::super::materials::MaterialParameters;
use crate::canvas_wgpu::CanvasRenderError;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Default)]
pub(super) struct MaterialSlots {
    pub(super) keys:
        HashMap<[u32; std::mem::size_of::<MaterialParameters>() / std::mem::size_of::<u32>()], u32>,
    pub(super) counts: Vec<u32>,
    pub(super) free: Vec<u32>,
}

impl MaterialSlots {
    /// 输入是装配后的唯一参数表。只在完整场景计划中调用；尚不是材质 Delta 通道。
    pub(super) fn synchronize(
        &mut self,
        values: &[MaterialParameters],
        mut rows: Vec<MaterialParameters>,
    ) -> Result<(Vec<u32>, Vec<MaterialParameters>), CanvasRenderError> {
        let live: HashSet<_> = values.iter().map(|value| value.signature()).collect();
        let mut removed = self
            .keys
            .iter()
            .filter(|(key, _)| !live.contains(*key))
            .map(|(key, slot)| (*key, *slot))
            .collect::<Vec<_>>();
        removed.sort_unstable_by_key(|(_, slot)| *slot);
        for (key, slot) in removed {
            self.keys.remove(&key);
            self.free.push(slot);
        }
        // 按最低槽位复用，连续多行数值编辑不会因 LIFO 顺序翻转而重写整段绘制引用。
        self.free.sort_unstable_by(|a, b| b.cmp(a));
        let mut slots = Vec::with_capacity(values.len());
        for value in values {
            if !value.is_finite() {
                return Err(CanvasRenderError::InvalidSceneMaterial {
                    reason: "材质参数必须是有限数值",
                });
            }
            let signature = value.signature();
            let slot = if let Some(slot) = self.keys.get(&signature) {
                *slot
            } else {
                let slot = if let Some(slot) = self.free.pop() {
                    rows[slot as usize] = *value;
                    slot
                } else {
                    let slot = u32::try_from(rows.len()).map_err(|_| {
                        CanvasRenderError::InvalidSceneMaterial {
                            reason: "材质参数槽位超过 u32 索引空间",
                        }
                    })?;
                    rows.push(*value);
                    slot
                };
                self.keys.insert(signature, slot);
                slot
            };
            slots.push(slot);
        }
        self.counts.resize(rows.len(), 0);
        self.counts.fill(0);
        Ok((slots, rows))
    }

    pub(super) fn active_count(&self) -> u32 {
        self.keys.len() as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retained_parameters_keep_slots_and_numeric_drag_reuses_removed_rows() {
        let retained = MaterialParameters {
            base_color: [1.0; 4],
            ..Default::default()
        };
        let edited = MaterialParameters {
            pbr: [0.0, 0.2, 1.0, 1.0],
            ..retained
        };
        let mut slots = MaterialSlots::default();
        let mut rows = Vec::new();
        let (indices, next) = slots
            .synchronize(&[retained, edited, retained], rows)
            .unwrap();
        rows = next;
        assert_eq!(indices, [0, 1, 0]);
        for index in 0..1000 {
            let edited = MaterialParameters {
                pbr: [0.0, index as f32 / 1000.0, 1.0, 1.0],
                ..retained
            };
            let (indices, next) = slots.synchronize(&[edited, retained], rows).unwrap();
            rows = next;
            assert_eq!(indices, [1, 0]);
            assert_eq!(rows.len(), 2);
        }
        assert_eq!(slots.active_count(), 2);
        assert_eq!(std::mem::size_of::<MaterialParameters>(), 224);
        assert_eq!(std::mem::offset_of!(MaterialParameters, pbr), 32);
        assert_eq!(std::mem::offset_of!(MaterialParameters, flags), 48);
    }
}
