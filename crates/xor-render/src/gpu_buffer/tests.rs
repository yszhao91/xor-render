//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn buffer_usage_operations() {
    let vertex = BufferUsage::VERTEX;
    let index = BufferUsage::INDEX;
    let combined = vertex.union(index);

    assert!(combined.contains(BufferUsage::VERTEX));
    assert!(combined.contains(BufferUsage::INDEX));
    assert!(!combined.contains(BufferUsage::UNIFORM));
}

#[test]
fn buffer_handle_validity() {
    let valid = BufferHandle::new(0);
    let invalid = BufferHandle::invalid();

    assert!(valid.is_valid());
    assert!(!invalid.is_valid());
}

#[test]
fn buffer_manager_creates_buffer() {
    let mut manager = GpuBufferManager::new();
    let desc = BufferDescriptor::new("test_buffer".to_string(), 1024, BufferUsage::VERTEX);

    let handle = manager.create_buffer(desc);
    assert!(handle.is_valid());
    assert_eq!(manager.buffer_count(), 1);
    assert_eq!(manager.total_allocated(), 1024);
}

#[test]
fn buffer_manager_destroys_buffer() {
    let mut manager = GpuBufferManager::new();
    let desc = BufferDescriptor::new("test_buffer".to_string(), 1024, BufferUsage::VERTEX);

    let handle = manager.create_buffer(desc);
    assert!(manager.destroy_buffer(handle));
    assert_eq!(manager.buffer_count(), 0);
    assert_eq!(manager.total_allocated(), 0);
}

#[test]
fn buffer_manager_gets_buffer_info() {
    let mut manager = GpuBufferManager::new();
    let desc = BufferDescriptor::new("test_buffer".to_string(), 1024, BufferUsage::VERTEX);

    let handle = manager.create_buffer(desc);
    let info = manager.get_buffer_info(handle);

    assert!(info.is_some());
    assert_eq!(info.unwrap().label, "test_buffer");
    assert_eq!(info.unwrap().size, 1024);
}

#[test]
fn buffer_manager_reference_counting() {
    let mut manager = GpuBufferManager::new();
    let desc = BufferDescriptor::new("test_buffer".to_string(), 1024, BufferUsage::VERTEX);

    let handle = manager.create_buffer(desc);
    assert_eq!(manager.ref_count(handle), 1);

    manager.add_ref(handle);
    assert_eq!(manager.ref_count(handle), 2);

    manager.release(handle);
    assert_eq!(manager.ref_count(handle), 1);
    assert_eq!(manager.buffer_count(), 1);

    manager.release(handle);
    assert_eq!(manager.buffer_count(), 0);
}

#[test]
fn buffer_manager_clears() {
    let mut manager = GpuBufferManager::new();
    let desc1 = BufferDescriptor::new("buffer1".to_string(), 1024, BufferUsage::VERTEX);
    let desc2 = BufferDescriptor::new("buffer2".to_string(), 2048, BufferUsage::INDEX);

    manager.create_buffer(desc1);
    manager.create_buffer(desc2);

    manager.clear();
    assert_eq!(manager.buffer_count(), 0);
    assert_eq!(manager.total_allocated(), 0);
}

#[test]
fn buffer_manager_contains() {
    let mut manager = GpuBufferManager::new();
    let desc = BufferDescriptor::new("test_buffer".to_string(), 1024, BufferUsage::VERTEX);

    let handle = manager.create_buffer(desc);
    assert!(manager.contains(handle));

    manager.destroy_buffer(handle);
    assert!(!manager.contains(handle));
}

#[test]
fn buffer_manager_all_handles() {
    let mut manager = GpuBufferManager::new();
    let desc1 = BufferDescriptor::new("buffer1".to_string(), 1024, BufferUsage::VERTEX);
    let desc2 = BufferDescriptor::new("buffer2".to_string(), 2048, BufferUsage::INDEX);

    manager.create_buffer(desc1);
    manager.create_buffer(desc2);

    let handles = manager.all_handles();
    assert_eq!(handles.len(), 2);
}

#[test]
fn buffer_descriptor_with_mapped() {
    let desc = BufferDescriptor::new("test_buffer".to_string(), 1024, BufferUsage::VERTEX)
        .with_mapped(true);

    assert!(desc.mapped_at_creation);
}

#[test]
fn buffer_usage_empty() {
    let empty = BufferUsage::empty();
    assert!(!empty.contains(BufferUsage::VERTEX));
    assert!(!empty.contains(BufferUsage::INDEX));
}
