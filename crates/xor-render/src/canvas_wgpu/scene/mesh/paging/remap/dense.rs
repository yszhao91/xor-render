//! 原source索引的有界稠密临时表；同一PageBuilder跨页复用，不保存作者/资产副本。
use crate::canvas_wgpu::CanvasRenderError;
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Slot {
    page: u32,
    local: u32,
    probe: u32,
}
pub(super) struct DenseRemap {
    slots: Vec<Slot>,
    page: u32,
    probe: u32,
}
impl DenseRemap {
    pub(super) fn new(count: usize, limit: u64) -> Result<Self, CanvasRenderError> {
        let required = (count as u64)
            .checked_mul(std::mem::size_of::<Slot>() as u64)
            .ok_or_else(|| super::super::layout::invalid("分页索引临时表费用溢出"))?;
        if required > limit {
            return Err(super::super::layout::capacity(
                "分页索引临时表",
                required,
                limit,
            ));
        }
        let mut slots = Vec::new();
        slots
            .try_reserve_exact(count)
            .map_err(|_| super::super::layout::invalid("分页索引临时表分配失败"))?;
        slots.resize(count, Slot::default());
        let result = Self {
            slots,
            page: 1,
            probe: 0,
        };
        if result.bytes() > limit {
            return Err(super::super::layout::capacity(
                "分页索引临时表实际容量",
                result.bytes(),
                limit,
            ));
        }
        Ok(result)
    }
    pub(super) fn bytes(&self) -> u64 {
        self.slots.capacity() as u64 * std::mem::size_of::<Slot>() as u64
    }
    pub(super) fn mapped(&self, index: u32) -> Result<Option<u32>, CanvasRenderError> {
        let slot = self
            .slots
            .get(index as usize)
            .ok_or_else(|| super::super::layout::invalid("几何页原索引越过完整CPU顶点域"))?;
        Ok((slot.page == self.page).then_some(slot.local))
    }
    pub(super) fn insert(&mut self, index: u32, local: u32) {
        let slot = &mut self.slots[index as usize]; // prepare已核真实source长度，票据独占同一表。
        slot.page = self.page;
        slot.local = local;
    }
    pub(super) fn next_page(&mut self) {
        if self.page == u32::MAX {
            for slot in &mut self.slots {
                slot.page = 0;
            }
            self.page = 1;
        } else {
            self.page += 1;
        }
    }
    pub(super) fn next_probe(&mut self) {
        if self.probe == u32::MAX {
            for slot in &mut self.slots {
                slot.probe = 0;
            }
            self.probe = 1;
        } else {
            self.probe += 1;
        }
    }
    pub(super) fn seen(&mut self, index: u32) -> Result<bool, CanvasRenderError> {
        let slot = self
            .slots
            .get_mut(index as usize)
            .ok_or_else(|| super::super::layout::invalid("几何页原索引越过完整CPU顶点域"))?;
        let seen = slot.probe == self.probe;
        slot.probe = self.probe;
        Ok(seen)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dense_page_and_probe_generation_wrap_clear_only_their_own_stamps() {
        let mut map = DenseRemap::new(3, 36).unwrap();
        assert!(DenseRemap::new(3, 35).is_err());
        assert!(DenseRemap::new(usize::MAX, 256).is_err());
        map.insert(1, 7);
        map.next_probe();
        assert!(!map.seen(1).unwrap());
        assert!(map.seen(1).unwrap());
        map.probe = u32::MAX;
        map.next_probe();
        assert!(!map.seen(1).unwrap());
        assert_eq!(map.mapped(1).unwrap(), Some(7));
        map.page = u32::MAX;
        map.next_page();
        assert_eq!(map.mapped(1).unwrap(), None);
        assert!(map.seen(1).unwrap());
        assert!(map.mapped(3).is_err());
        assert!(map.seen(u32::MAX).is_err());
    }
}
