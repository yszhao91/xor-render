//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_instance_data_creation() {
    let instance = InstanceData::new([[1.0, 0.0, 0.0, 0.0]; 4], [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(instance.color, [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn test_instance_data_identity() {
    let instance = InstanceData::identity();
    assert_eq!(instance.transform[0], [1.0, 0.0, 0.0, 0.0]);
    assert_eq!(instance.transform[1], [0.0, 1.0, 0.0, 0.0]);
    assert_eq!(instance.transform[2], [0.0, 0.0, 1.0, 0.0]);
    assert_eq!(instance.transform[3], [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(instance.color, [1.0, 1.0, 1.0, 1.0]);
}

#[test]
fn test_instance_data_with_position() {
    let instance = InstanceData::with_position(1.0, 2.0, 3.0);
    assert_eq!(instance.transform[3], [1.0, 2.0, 3.0, 1.0]);
}

#[test]
fn test_instance_data_with_color() {
    let instance = InstanceData::identity().with_color([0.5, 0.5, 0.5, 1.0]);
    assert_eq!(instance.color, [0.5, 0.5, 0.5, 1.0]);
}

#[test]
fn test_create_instance_buffer() {
    let mut manager = InstanceBufferManager::new();
    let handle = manager.create_buffer(100);

    assert!(handle.is_valid());
    assert_eq!(manager.buffer_count(), 1);
    assert_eq!(manager.buffer_capacity(handle), 100);
}

#[test]
fn test_add_instance() {
    let mut manager = InstanceBufferManager::new();
    let handle = manager.create_buffer(10);

    let instance = InstanceData::identity();
    assert!(manager.add_instance(handle, instance).is_ok());
    assert_eq!(manager.instance_count(handle), 1);
    assert_eq!(manager.total_instance_count(), 1);
}

#[test]
fn test_add_instances_batch() {
    let mut manager = InstanceBufferManager::new();
    let handle = manager.create_buffer(10);

    let instances = vec![
        InstanceData::with_position(0.0, 0.0, 0.0),
        InstanceData::with_position(1.0, 0.0, 0.0),
        InstanceData::with_position(2.0, 0.0, 0.0),
    ];

    assert!(manager.add_instances(handle, &instances).is_ok());
    assert_eq!(manager.instance_count(handle), 3);
}

#[test]
fn test_buffer_full() {
    let mut manager = InstanceBufferManager::new();
    let handle = manager.create_buffer(2);

    let instance = InstanceData::identity();
    manager.add_instance(handle, instance).unwrap();
    manager.add_instance(handle, instance).unwrap();

    assert!(manager.is_buffer_full(handle));
    assert!(manager.add_instance(handle, instance).is_err());
}

#[test]
fn test_clear_buffer() {
    let mut manager = InstanceBufferManager::new();
    let handle = manager.create_buffer(10);

    let instance = InstanceData::identity();
    manager.add_instance(handle, instance).unwrap();
    manager.add_instance(handle, instance).unwrap();

    assert_eq!(manager.instance_count(handle), 2);
    manager.clear_buffer(handle);
    assert_eq!(manager.instance_count(handle), 0);
}

#[test]
fn test_destroy_buffer() {
    let mut manager = InstanceBufferManager::new();
    let handle = manager.create_buffer(10);

    assert!(manager.contains(handle));
    assert!(manager.destroy_buffer(handle));
    assert!(!manager.contains(handle));
    assert_eq!(manager.buffer_count(), 0);
}

#[test]
fn test_memory_usage() {
    let mut manager = InstanceBufferManager::new();
    let handle = manager.create_buffer(100);

    let expected_memory = 100 * InstanceData::size_in_bytes();
    assert_eq!(manager.buffer_memory_usage(handle), expected_memory);
    assert_eq!(manager.total_memory_usage(), expected_memory);
}

#[test]
fn test_dirty_flag() {
    let mut manager = InstanceBufferManager::new();
    let handle = manager.create_buffer(10);

    assert!(!manager.is_dirty(handle));

    let instance = InstanceData::identity();
    manager.add_instance(handle, instance).unwrap();
    assert!(manager.is_dirty(handle));

    manager.mark_clean(handle);
    assert!(!manager.is_dirty(handle));
}

#[test]
fn test_get_instances() {
    let mut manager = InstanceBufferManager::new();
    let handle = manager.create_buffer(10);

    let instances = vec![
        InstanceData::with_position(0.0, 0.0, 0.0),
        InstanceData::with_position(1.0, 0.0, 0.0),
    ];

    manager.add_instances(handle, &instances).unwrap();

    let retrieved = manager.get_instances(handle).unwrap();
    assert_eq!(retrieved.len(), 2);
    assert_eq!(retrieved[0].transform[3], [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(retrieved[1].transform[3], [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn test_clear_all() {
    let mut manager = InstanceBufferManager::new();
    let handle1 = manager.create_buffer(10);
    let handle2 = manager.create_buffer(10);

    let instance = InstanceData::identity();
    manager.add_instance(handle1, instance).unwrap();
    manager.add_instance(handle2, instance).unwrap();

    assert_eq!(manager.total_instance_count(), 2);
    manager.clear_all();
    assert_eq!(manager.total_instance_count(), 0);
}

#[test]
fn test_reset() {
    let mut manager = InstanceBufferManager::new();
    manager.create_buffer(10);
    manager.create_buffer(20);

    assert_eq!(manager.buffer_count(), 2);
    manager.reset();
    assert_eq!(manager.buffer_count(), 0);
    assert_eq!(manager.total_memory_usage(), 0);
}

#[test]
fn test_invalid_handle() {
    let manager = InstanceBufferManager::new();
    let invalid = InstanceBufferHandle::invalid();

    assert!(!invalid.is_valid());
    assert!(!manager.contains(invalid));
    assert_eq!(manager.instance_count(invalid), 0);
}

#[test]
fn test_instance_data_size() {
    let size = InstanceData::size_in_bytes();
    // 16 floats for transform + 4 floats for color = 20 floats = 80 bytes
    assert_eq!(size, 80);
}
