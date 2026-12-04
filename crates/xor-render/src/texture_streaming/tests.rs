//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_mip_level_creation() {
    let mip = MipLevel::new(0, 512, 512, 1024 * 1024);
    assert_eq!(mip.level, 0);
    assert_eq!(mip.width, 512);
    assert_eq!(mip.height, 512);
    assert!(!mip.loaded);
}

#[test]
fn test_streamed_texture_creation() {
    let texture = StreamedTexture::new(1, 4, 256, 256);
    assert_eq!(texture.handle, 1);
    assert_eq!(texture.mip_levels.len(), 4);
    assert_eq!(texture.current_mip, 3);
}

#[test]
fn test_streamed_texture_mip_sizes() {
    let texture = StreamedTexture::new(1, 3, 128, 128);
    assert_eq!(texture.mip_levels[0].width, 128);
    assert_eq!(texture.mip_levels[1].width, 64);
    assert_eq!(texture.mip_levels[2].width, 32);
}

#[test]
fn test_streamed_texture_memory() {
    let mut texture = StreamedTexture::new(1, 2, 64, 64);
    assert_eq!(texture.loaded_memory(), 0);

    texture.mip_levels[0].loaded = true;
    assert!(texture.loaded_memory() > 0);
    assert!(texture.loaded_memory() < texture.total_memory());
}

#[test]
fn test_texture_load_request() {
    let request = TextureLoadRequest::new(1, 0, 0.8);
    assert_eq!(request.handle, 1);
    assert_eq!(request.target_mip, 0);
    assert_eq!(request.priority, 0.8);
}

#[test]
fn test_streaming_manager_creation() {
    let manager = TextureStreamingManager::new(256);
    assert_eq!(manager.memory_budget(), 256 * 1024 * 1024);
    assert_eq!(manager.memory_usage(), 0);
}

#[test]
fn test_register_texture() {
    let mut manager = TextureStreamingManager::new(256);
    let handle = manager.register_texture(4, 512, 512);
    assert_eq!(handle, 1);
    assert_eq!(manager.texture_count(), 1);
}

#[test]
fn test_request_load() {
    let mut manager = TextureStreamingManager::new(256);
    let handle = manager.register_texture(4, 256, 256);

    manager.request_load(handle, 0, 1.0);
    assert_eq!(manager.queue_length(), 1);
}

#[test]
fn test_process_loading_queue() {
    let mut manager = TextureStreamingManager::new(256);
    let handle = manager.register_texture(4, 128, 128);

    manager.request_load(handle, 2, 0.8);
    let processed = manager.process_loading_queue().unwrap();

    assert_eq!(processed, 1);
    assert!(manager.memory_usage() > 0);
}

#[test]
fn test_memory_budget_limit() {
    let mut manager = TextureStreamingManager::new(1); // 只有1MB预算
    let handle = manager.register_texture(8, 1024, 1024); // 大纹理

    manager.request_load(handle, 0, 1.0);
    let _ = manager.process_loading_queue();

    // 应该因为内存不足而无法加载最高Mip
    assert!(manager.memory_usage() <= manager.memory_budget());
}

#[test]
fn test_priority_sorting() {
    let mut manager = TextureStreamingManager::new(256);
    let h1 = manager.register_texture(2, 64, 64);
    let h2 = manager.register_texture(2, 64, 64);

    manager.request_load(h1, 0, 0.3);
    manager.request_load(h2, 0, 0.9);

    // 高优先级应该先处理
    let queue = manager.loading_queue.read();
    assert_eq!(queue[0].priority, 0.9);
    assert_eq!(queue[1].priority, 0.3);
}

#[test]
fn test_texture_touch() {
    let mut texture = StreamedTexture::new(1, 2, 64, 64);
    let time1 = texture.last_access_time;

    std::thread::sleep(std::time::Duration::from_millis(10));
    texture.touch();

    assert!(texture.last_access_time > time1);
}

#[test]
fn test_clear() {
    let mut manager = TextureStreamingManager::new(256);
    manager.register_texture(2, 64, 64);
    manager.request_load(1, 0, 1.0);

    manager.clear();

    assert_eq!(manager.texture_count(), 0);
    assert_eq!(manager.queue_length(), 0);
    assert_eq!(manager.memory_usage(), 0);
}

#[test]
fn test_multiple_textures() {
    let mut manager = TextureStreamingManager::new(256);
    let h1 = manager.register_texture(3, 128, 128);
    let h2 = manager.register_texture(3, 128, 128);

    assert_ne!(h1, h2);
    assert_eq!(manager.texture_count(), 2);
}

#[test]
fn test_get_texture() {
    let mut manager = TextureStreamingManager::new(256);
    let handle = manager.register_texture(2, 64, 64);

    let texture = manager.get_texture(handle);
    assert!(texture.is_some());
    assert_eq!(texture.unwrap().handle, handle);
}
