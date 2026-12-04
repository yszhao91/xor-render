use parking_lot::RwLock;
/// 纹理流式加载系统
///
/// 提供异步纹理加载、Mipmap流式传输、内存预算管理
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use web_time::Instant;
use xor_base::{XorError, XorResult};

/// 纹理句柄
pub type TextureHandle = u64;

/// 纹理流式加载管理器
pub struct TextureStreamingManager {
    /// 已加载的纹理
    textures: Arc<RwLock<HashMap<TextureHandle, StreamedTexture>>>,
    /// 加载队列
    loading_queue: Arc<RwLock<VecDeque<TextureLoadRequest>>>,
    /// 内存预算（字节）
    memory_budget: usize,
    /// 当前内存使用
    current_memory_usage: Arc<RwLock<usize>>,
    /// 下一个纹理句柄
    next_handle: TextureHandle,
}

impl TextureStreamingManager {
    /// 创建新的流式加载管理器
    pub fn new(memory_budget_mb: usize) -> Self {
        Self {
            textures: Arc::new(RwLock::new(HashMap::new())),
            loading_queue: Arc::new(RwLock::new(VecDeque::new())),
            memory_budget: memory_budget_mb * 1024 * 1024,
            current_memory_usage: Arc::new(RwLock::new(0)),
            next_handle: 1,
        }
    }

    /// 注册纹理
    pub fn register_texture(
        &mut self,
        mip_count: u32,
        base_width: u32,
        base_height: u32,
    ) -> TextureHandle {
        let handle = self.next_handle;
        self.next_handle += 1;

        let texture = StreamedTexture::new(handle, mip_count, base_width, base_height);
        self.textures.write().insert(handle, texture);

        handle
    }

    /// 请求加载纹理到指定Mip级别
    pub fn request_load(&self, handle: TextureHandle, target_mip: u32, priority: f32) {
        let request = TextureLoadRequest::new(handle, target_mip, priority);
        let mut queue = self.loading_queue.write();
        queue.push_back(request);
        // 按优先级排序
        queue
            .make_contiguous()
            .sort_by(|a, b| b.priority.partial_cmp(&a.priority).unwrap());
    }

    /// 处理加载队列
    pub fn process_loading_queue(&self) -> XorResult<usize> {
        let mut processed = 0;
        let mut queue = self.loading_queue.write();

        while let Some(request) = queue.pop_front() {
            // 检查内存预算
            if !self.check_memory_budget(request.handle, request.target_mip)? {
                // 尝试卸载低优先级纹理
                self.evict_low_priority_textures()?;

                // 再次检查
                if !self.check_memory_budget(request.handle, request.target_mip)? {
                    // 内存不足，放回队列
                    queue.push_front(request);
                    break;
                }
            }

            // 执行加载
            self.load_mip_level(request.handle, request.target_mip)?;
            processed += 1;

            // 限制每帧处理数量
            if processed >= 5 {
                break;
            }
        }

        Ok(processed)
    }

    /// 加载Mip级别
    fn load_mip_level(&self, handle: TextureHandle, target_mip: u32) -> XorResult<()> {
        let mut textures = self.textures.write();
        let texture = textures
            .get_mut(&handle)
            .ok_or_else(|| XorError::message("Texture not found"))?;

        // 加载从current_mip到target_mip的所有级别
        for level in (target_mip..=texture.current_mip).rev() {
            if let Some(mip) = texture.mip_levels.get_mut(level as usize) {
                if !mip.loaded {
                    mip.loaded = true;
                    let mut usage = self.current_memory_usage.write();
                    *usage += mip.size;
                }
            }
        }

        texture.current_mip = target_mip;
        texture.touch();

        Ok(())
    }

    /// 检查内存预算
    fn check_memory_budget(&self, handle: TextureHandle, target_mip: u32) -> XorResult<bool> {
        let textures = self.textures.read();
        let texture = textures
            .get(&handle)
            .ok_or_else(|| XorError::message("Texture not found"))?;

        let mut required_memory = 0;
        for level in target_mip..=texture.current_mip {
            if let Some(mip) = texture.mip_levels.get(level as usize) {
                if !mip.loaded {
                    required_memory += mip.size;
                }
            }
        }

        let current_usage = *self.current_memory_usage.read();
        Ok(current_usage + required_memory <= self.memory_budget)
    }

    /// 卸载低优先级纹理
    fn evict_low_priority_textures(&self) -> XorResult<()> {
        let mut textures = self.textures.write();
        let mut candidates: Vec<_> = textures
            .iter_mut()
            .filter(|(_, t)| t.current_mip < t.mip_levels.len() as u32 - 1)
            .collect();

        // 按优先级和访问时间排序
        candidates.sort_by(|a, b| {
            let score_a = a.1.priority - a.1.last_access_time.elapsed().as_secs_f32() * 0.1;
            let score_b = b.1.priority - b.1.last_access_time.elapsed().as_secs_f32() * 0.1;
            score_a.partial_cmp(&score_b).unwrap()
        });

        // 卸载最低优先级纹理的高Mip级别
        if let Some((_, texture)) = candidates.first_mut() {
            if texture.current_mip > 0 {
                let old_mip = texture.current_mip;
                texture.current_mip += 1;

                if let Some(mip) = texture.mip_levels.get_mut(old_mip as usize) {
                    if mip.loaded {
                        mip.loaded = false;
                        let mut usage = self.current_memory_usage.write();
                        *usage = usage.saturating_sub(mip.size);
                    }
                }
            }
        }

        Ok(())
    }

    /// 获取纹理信息
    pub fn get_texture(&self, handle: TextureHandle) -> Option<StreamedTexture> {
        self.textures.read().get(&handle).cloned()
    }

    /// 获取内存使用统计
    pub fn memory_usage(&self) -> usize {
        *self.current_memory_usage.read()
    }

    /// 获取内存预算
    pub fn memory_budget(&self) -> usize {
        self.memory_budget
    }

    /// 获取纹理数量
    pub fn texture_count(&self) -> usize {
        self.textures.read().len()
    }

    /// 获取队列长度
    pub fn queue_length(&self) -> usize {
        self.loading_queue.read().len()
    }

    /// 清空所有纹理
    pub fn clear(&mut self) {
        self.textures.write().clear();
        self.loading_queue.write().clear();
        *self.current_memory_usage.write() = 0;
    }
}

#[cfg(test)]
mod tests;

#[path = "texture_streaming/texture.rs"]
mod texture;
pub use texture::MipLevel;
pub use texture::StreamedTexture;
pub use texture::TextureLoadRequest;
