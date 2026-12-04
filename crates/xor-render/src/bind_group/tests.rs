//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn shader_stage_operations() {
    let vertex = ShaderStage::VERTEX;
    let fragment = ShaderStage::FRAGMENT;
    let all = vertex.union(fragment);

    assert!(all.contains(ShaderStage::VERTEX));
    assert!(all.contains(ShaderStage::FRAGMENT));
    assert!(!all.contains(ShaderStage::COMPUTE));
}

#[test]
fn bind_group_layout_creates() {
    let mut layout = BindGroupLayout::new("test_layout".to_string());
    layout.add_entry(BindGroupLayoutEntry {
        binding: 0,
        binding_type: BindingType::UniformBuffer,
        visibility: ShaderStage::VERTEX,
    });

    assert_eq!(layout.name(), "test_layout");
    assert_eq!(layout.entries().len(), 1);
    assert!(layout.find_entry(0).is_some());
    assert!(layout.find_entry(1).is_none());
}

#[test]
fn bind_group_creates_with_layout() {
    let mut layout = BindGroupLayout::new("test_layout".to_string());
    layout.add_entry(BindGroupLayoutEntry {
        binding: 0,
        binding_type: BindingType::UniformBuffer,
        visibility: ShaderStage::VERTEX,
    });

    let mut bind_group = BindGroup::new(layout);
    bind_group.add_entry(BindGroupEntry {
        binding: 0,
        resource: BindingResource::Buffer {
            offset: 0,
            size: 256,
        },
    });

    assert_eq!(bind_group.entries().len(), 1);
    assert!(bind_group.find_entry(0).is_some());
}

#[test]
fn bind_group_manager_registers_layout() {
    let mut manager = BindGroupManager::new();
    let layout = BindGroupLayout::new("test_layout".to_string());

    manager.register_layout(layout);
    assert_eq!(manager.layout_count(), 1);
    assert!(manager.get_layout("test_layout").is_some());
}

#[test]
fn bind_group_manager_creates_bind_group() {
    let mut manager = BindGroupManager::new();
    let layout = BindGroupLayout::new("test_layout".to_string());
    manager.register_layout(layout);

    let bind_group = manager.create_bind_group("test_group".to_string(), "test_layout");
    assert!(bind_group.is_some());
    assert_eq!(manager.bind_group_count(), 1);
}

#[test]
fn bind_group_manager_removes_bind_group() {
    let mut manager = BindGroupManager::new();
    let layout = BindGroupLayout::new("test_layout".to_string());
    manager.register_layout(layout);
    manager.create_bind_group("test_group".to_string(), "test_layout");

    assert!(manager.remove_bind_group("test_group"));
    assert_eq!(manager.bind_group_count(), 0);
}

#[test]
fn bind_group_manager_clears() {
    let mut manager = BindGroupManager::new();
    let layout = BindGroupLayout::new("test_layout".to_string());
    manager.register_layout(layout);
    manager.create_bind_group("test_group1".to_string(), "test_layout");
    manager.create_bind_group("test_group2".to_string(), "test_layout");

    manager.clear();
    assert_eq!(manager.bind_group_count(), 0);
}

#[test]
fn bind_group_layout_finds_entry() {
    let mut layout = BindGroupLayout::new("test_layout".to_string());
    layout.add_entry(BindGroupLayoutEntry {
        binding: 0,
        binding_type: BindingType::UniformBuffer,
        visibility: ShaderStage::VERTEX,
    });
    layout.add_entry(BindGroupLayoutEntry {
        binding: 1,
        binding_type: BindingType::Texture2D,
        visibility: ShaderStage::FRAGMENT,
    });

    let entry = layout.find_entry(1);
    assert!(entry.is_some());
    assert_eq!(entry.unwrap().binding_type, BindingType::Texture2D);
}

#[test]
fn bind_group_finds_entry() {
    let layout = BindGroupLayout::new("test_layout".to_string());
    let mut bind_group = BindGroup::new(layout);
    bind_group.add_entry(BindGroupEntry {
        binding: 0,
        resource: BindingResource::Buffer {
            offset: 0,
            size: 256,
        },
    });
    bind_group.add_entry(BindGroupEntry {
        binding: 1,
        resource: BindingResource::Texture,
    });

    let entry = bind_group.find_entry(1);
    assert!(entry.is_some());
    assert!(matches!(entry.unwrap().resource, BindingResource::Texture));
}

#[test]
fn shader_stage_all_contains_all_stages() {
    let all = ShaderStage::ALL;
    assert!(all.contains(ShaderStage::VERTEX));
    assert!(all.contains(ShaderStage::FRAGMENT));
    assert!(all.contains(ShaderStage::COMPUTE));
}
