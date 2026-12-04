//! 原所有者的pool职责；复用同一模型和执行合同。

/// 内存块
#[derive(Debug, Clone)]
pub struct MemoryBlock {
    pub size: usize,
    pub offset: usize,
    pub is_free: bool,
}

impl MemoryBlock {
    pub fn new(size: usize, offset: usize) -> Self {
        Self {
            size,
            offset,
            is_free: true,
        }
    }

    pub fn allocate(&mut self) {
        self.is_free = false;
    }

    pub fn free(&mut self) {
        self.is_free = true;
    }
}

/// 内存池
pub struct MemoryPool {
    pub(super) total_size: usize,
    pub(super) blocks: Vec<MemoryBlock>,
    pub(super) allocated: usize,
}

impl MemoryPool {
    pub fn new(size: usize) -> Self {
        let initial_block = MemoryBlock::new(size, 0);
        Self {
            total_size: size,
            blocks: vec![initial_block],
            allocated: 0,
        }
    }

    pub fn allocate(&mut self, size: usize) -> Option<usize> {
        // 找到第一个足够大的空闲块
        for i in 0..self.blocks.len() {
            if self.blocks[i].is_free && self.blocks[i].size >= size {
                let offset = self.blocks[i].offset;
                let remaining = self.blocks[i].size - size;

                // 分配块
                self.blocks[i].size = size;
                self.blocks[i].allocate();
                self.allocated += size;

                // 如果有剩余空间，创建新的空闲块
                if remaining > 0 {
                    let new_block = MemoryBlock::new(remaining, offset + size);
                    self.blocks.insert(i + 1, new_block);
                }

                return Some(offset);
            }
        }

        None
    }

    pub fn free(&mut self, offset: usize) -> bool {
        for block in &mut self.blocks {
            if block.offset == offset && !block.is_free {
                block.free();
                self.allocated -= block.size;
                self.merge_free_blocks();
                return true;
            }
        }
        false
    }

    pub(super) fn merge_free_blocks(&mut self) {
        let mut i = 0;
        while i < self.blocks.len().saturating_sub(1) {
            if self.blocks[i].is_free && self.blocks[i + 1].is_free {
                self.blocks[i].size += self.blocks[i + 1].size;
                self.blocks.remove(i + 1);
            } else {
                i += 1;
            }
        }
    }

    pub fn total_size(&self) -> usize {
        self.total_size
    }

    pub fn allocated(&self) -> usize {
        self.allocated
    }

    pub fn available(&self) -> usize {
        self.total_size - self.allocated
    }

    pub fn fragmentation(&self) -> f32 {
        let free_blocks = self.blocks.iter().filter(|b| b.is_free).count();
        if free_blocks == 0 {
            0.0
        } else {
            free_blocks as f32 / self.blocks.len() as f32
        }
    }
}
