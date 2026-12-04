use crate::texture::{SamplerDescriptor, TextureFormat, TextureUsage};
use std::collections::HashMap;

/// 中文说明：纹理句柄（用于引用纹理资源）
pub type TextureHandle = u64;

/// 中文说明：纹理描述符
#[derive(Debug, Clone)]
pub struct TextureDescriptor {
    pub width: u32,
    pub height: u32,
    pub depth: u32,
    pub format: TextureFormat,
    pub usage: TextureUsage,
    pub mip_levels: u32,
}

impl TextureDescriptor {
    pub fn new_2d(width: u32, height: u32, format: TextureFormat) -> Self {
        Self {
            width,
            height,
            depth: 1,
            format,
            usage: TextureUsage::default(),
            mip_levels: 1,
        }
    }

    pub fn with_usage(mut self, usage: TextureUsage) -> Self {
        self.usage = usage;
        self
    }

    pub fn with_mip_levels(mut self, levels: u32) -> Self {
        self.mip_levels = levels;
        self
    }
}

/// 中文说明：纹理资源
#[derive(Debug)]
pub struct Texture {
    pub handle: TextureHandle,
    pub descriptor: TextureDescriptor,
    pub sampler: SamplerDescriptor,
    pub data: Vec<u8>,
}

impl Texture {
    pub fn new(handle: TextureHandle, descriptor: TextureDescriptor, data: Vec<u8>) -> Self {
        Self {
            handle,
            descriptor,
            sampler: SamplerDescriptor::default(),
            data,
        }
    }

    pub fn with_sampler(mut self, sampler: SamplerDescriptor) -> Self {
        self.sampler = sampler;
        self
    }

    pub fn width(&self) -> u32 {
        self.descriptor.width
    }

    pub fn height(&self) -> u32 {
        self.descriptor.height
    }

    pub fn format(&self) -> TextureFormat {
        self.descriptor.format
    }
}

/// 中文说明：纹理管理器
#[derive(Debug, Default)]
pub struct TextureManager {
    textures: HashMap<TextureHandle, Texture>,
    next_handle: TextureHandle,
}

impl TextureManager {
    pub fn new() -> Self {
        Self {
            textures: HashMap::new(),
            next_handle: 1,
        }
    }

    /// 创建纹理并返回句柄
    pub fn create_texture(
        &mut self,
        descriptor: TextureDescriptor,
        data: Vec<u8>,
    ) -> TextureHandle {
        let handle = self.next_handle;
        self.next_handle += 1;

        let texture = Texture::new(handle, descriptor, data);
        self.textures.insert(handle, texture);
        handle
    }

    /// 获取纹理
    pub fn get(&self, handle: TextureHandle) -> Option<&Texture> {
        self.textures.get(&handle)
    }

    /// 获取可变纹理
    pub fn get_mut(&mut self, handle: TextureHandle) -> Option<&mut Texture> {
        self.textures.get_mut(&handle)
    }

    /// 移除纹理
    pub fn remove(&mut self, handle: TextureHandle) -> Option<Texture> {
        self.textures.remove(&handle)
    }

    /// 纹理数量
    pub fn len(&self) -> usize {
        self.textures.len()
    }

    /// 是否为空
    pub fn is_empty(&self) -> bool {
        self.textures.is_empty()
    }

    /// 清空所有纹理
    pub fn clear(&mut self) {
        self.textures.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_texture_descriptor_2d() {
        let desc = TextureDescriptor::new_2d(512, 512, TextureFormat::Rgba8Unorm);
        assert_eq!(desc.width, 512);
        assert_eq!(desc.height, 512);
        assert_eq!(desc.depth, 1);
        assert_eq!(desc.format, TextureFormat::Rgba8Unorm);
    }

    #[test]
    fn test_texture_descriptor_builder() {
        let desc = TextureDescriptor::new_2d(256, 256, TextureFormat::Rgba8Unorm)
            .with_usage(TextureUsage::RENDER_TARGET)
            .with_mip_levels(4);
        assert_eq!(desc.mip_levels, 4);
        assert!(desc.usage.contains(TextureUsage::RENDER_TARGET));
    }

    #[test]
    fn test_texture_creation() {
        let desc = TextureDescriptor::new_2d(64, 64, TextureFormat::Rgba8Unorm);
        let data = vec![0u8; 64 * 64 * 4];
        let texture = Texture::new(1, desc, data);
        assert_eq!(texture.handle, 1);
        assert_eq!(texture.width(), 64);
        assert_eq!(texture.height(), 64);
    }

    #[test]
    fn test_texture_manager_create() {
        let mut manager = TextureManager::new();
        let desc = TextureDescriptor::new_2d(128, 128, TextureFormat::Rgba8Unorm);
        let data = vec![0u8; 128 * 128 * 4];

        let handle = manager.create_texture(desc, data);
        assert_eq!(handle, 1);
        assert_eq!(manager.len(), 1);
    }

    #[test]
    fn test_texture_manager_get() {
        let mut manager = TextureManager::new();
        let desc = TextureDescriptor::new_2d(64, 64, TextureFormat::Rgba8Unorm);
        let data = vec![0u8; 64 * 64 * 4];

        let handle = manager.create_texture(desc, data);
        let texture = manager.get(handle);
        assert!(texture.is_some());
        assert_eq!(texture.unwrap().width(), 64);
    }

    #[test]
    fn test_texture_manager_remove() {
        let mut manager = TextureManager::new();
        let desc = TextureDescriptor::new_2d(32, 32, TextureFormat::Rgba8Unorm);
        let data = vec![0u8; 32 * 32 * 4];

        let handle = manager.create_texture(desc, data);
        assert_eq!(manager.len(), 1);

        let removed = manager.remove(handle);
        assert!(removed.is_some());
        assert_eq!(manager.len(), 0);
    }

    #[test]
    fn test_texture_manager_multiple() {
        let mut manager = TextureManager::new();

        let handle1 = manager.create_texture(
            TextureDescriptor::new_2d(64, 64, TextureFormat::Rgba8Unorm),
            vec![0u8; 64 * 64 * 4],
        );
        let handle2 = manager.create_texture(
            TextureDescriptor::new_2d(128, 128, TextureFormat::Rgba16Float),
            vec![0u8; 128 * 128 * 8],
        );

        assert_eq!(manager.len(), 2);
        assert_ne!(handle1, handle2);
        assert!(manager.get(handle1).is_some());
        assert!(manager.get(handle2).is_some());
    }
}
