//! 原所有者的texture职责；复用同一模型和执行合同。
use super::*;

/// Mipmap级别数据
#[derive(Debug, Clone)]
pub struct MipLevel {
    /// Mip级别（0=最高分辨率）
    pub level: u32,
    /// 宽度
    pub width: u32,
    /// 高度
    pub height: u32,
    /// 数据大小（字节）
    pub size: usize,
    /// 是否已加载
    pub loaded: bool,
}

impl MipLevel {
    pub fn new(level: u32, width: u32, height: u32, size: usize) -> Self {
        Self {
            level,
            width,
            height,
            size,
            loaded: false,
        }
    }
}

/// 流式纹理
#[derive(Debug)]
pub struct StreamedTexture {
    /// 纹理句柄
    pub handle: TextureHandle,
    /// Mipmap级别列表
    pub mip_levels: Vec<MipLevel>,
    /// 优先级（0.0-1.0）
    pub priority: f32,
    /// 最后访问时间
    pub last_access_time: Instant,
    /// 当前加载的最高Mip级别
    pub current_mip: u32,
}

impl StreamedTexture {
    pub fn new(handle: TextureHandle, mip_count: u32, base_width: u32, base_height: u32) -> Self {
        let mut mip_levels = Vec::new();
        let mut width = base_width;
        let mut height = base_height;

        for level in 0..mip_count {
            let size = (width * height * 4) as usize; // 假设RGBA8格式
            mip_levels.push(MipLevel::new(level, width, height, size));
            width = (width / 2).max(1);
            height = (height / 2).max(1);
        }

        Self {
            handle,
            mip_levels,
            priority: 0.5,
            last_access_time: Instant::now(),
            current_mip: mip_count - 1, // 从最低分辨率开始
        }
    }

    /// 更新访问时间
    pub fn touch(&mut self) {
        self.last_access_time = Instant::now();
    }

    /// 获取已加载的内存大小
    pub fn loaded_memory(&self) -> usize {
        self.mip_levels
            .iter()
            .filter(|m| m.loaded)
            .map(|m| m.size)
            .sum()
    }

    /// 获取总内存大小
    pub fn total_memory(&self) -> usize {
        self.mip_levels.iter().map(|m| m.size).sum()
    }
}

/// 纹理加载请求
#[derive(Debug, Clone)]
pub struct TextureLoadRequest {
    /// 纹理句柄
    pub handle: TextureHandle,
    /// 目标Mip级别
    pub target_mip: u32,
    /// 优先级
    pub priority: f32,
    /// 请求时间
    pub request_time: Instant,
}

impl TextureLoadRequest {
    pub fn new(handle: TextureHandle, target_mip: u32, priority: f32) -> Self {
        Self {
            handle,
            target_mip,
            priority,
            request_time: Instant::now(),
        }
    }
}

impl Clone for StreamedTexture {
    fn clone(&self) -> Self {
        Self {
            handle: self.handle,
            mip_levels: self.mip_levels.clone(),
            priority: self.priority,
            last_access_time: self.last_access_time,
            current_mip: self.current_mip,
        }
    }
}
