//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;
use crate::material::Material;

#[test]
fn test_material_instance_creation() {
    let parent_id = AssetId::from_u64(1);
    let instance = MaterialInstance::new(parent_id);

    assert_eq!(instance.parent, parent_id);
    assert!(instance.parameter_overrides.is_empty());
}

#[test]
fn test_material_instance_overrides() {
    let parent_id = AssetId::from_u64(1);
    let mut instance = MaterialInstance::new(parent_id);

    instance.override_float("metallic", 0.8);
    instance.override_vec4("albedo", [1.0, 0.0, 0.0, 1.0]);

    assert!(instance.get_override("metallic").is_some());
    assert!(instance.get_override("albedo").is_some());
    assert!(instance.get_override("missing").is_none());
}

#[test]
fn test_material_system_add_material() {
    let mut system = MaterialSystem::new();
    let material_id = AssetId::from_u64(1);
    let material = Material::new();

    system.add_material(material_id, material);

    assert!(system.get_material(material_id).is_some());
    assert_eq!(system.material_count(), 1);
}

#[test]
fn test_material_system_create_material() {
    let mut system = MaterialSystem::new();
    let material = Material::new();

    let id = system.create_material(material);

    assert!(system.get_material(id).is_some());
    assert_eq!(system.material_count(), 1);
}

#[test]
fn test_material_system_remove_material() {
    let mut system = MaterialSystem::new();
    let material_id = AssetId::from_u64(1);
    let material = Material::new();

    system.add_material(material_id, material);
    assert_eq!(system.material_count(), 1);

    let removed = system.remove_material(material_id);
    assert!(removed.is_some());
    assert_eq!(system.material_count(), 0);
}

#[test]
fn test_material_system_add_instance() {
    let mut system = MaterialSystem::new();
    let parent_id = AssetId::from_u64(1);
    let instance_id = AssetId::from_u64(2);
    let instance = MaterialInstance::new(parent_id);

    system.add_instance(instance_id, instance);

    assert!(system.get_instance(instance_id).is_some());
    assert_eq!(system.instance_count(), 1);
}

#[test]
fn test_material_system_create_instance() {
    let mut system = MaterialSystem::new();
    let parent_id = AssetId::from_u64(1);

    let id = system.create_instance(parent_id);

    assert!(system.get_instance(id).is_some());
    assert_eq!(system.instance_count(), 1);
}

#[test]
fn test_material_system_resolve_instance() {
    let mut system = MaterialSystem::new();

    // 创建父材质
    let parent_id = AssetId::from_u64(1);
    let mut parent = Material::new();
    parent.properties.metallic = 0.5;
    parent.properties.roughness = 0.5;
    system.add_material(parent_id, parent);

    // 创建实例并覆盖参数
    let instance_id = AssetId::from_u64(2);
    let mut instance = MaterialInstance::new(parent_id);
    instance.override_float("metallic", 0.9);
    system.add_instance(instance_id, instance);

    // 解析实例
    let resolved = system.resolve_instance(instance_id).unwrap();

    // 验证覆盖生效
    assert_eq!(resolved.properties.metallic, 0.9);
    // 验证未覆盖的参数保持原值
    assert_eq!(resolved.properties.roughness, 0.5);
}

#[test]
fn test_material_system_resolve_missing_instance() {
    let system = MaterialSystem::new();
    let result = system.resolve_instance(AssetId::from_u64(999));

    assert!(result.is_err());
}

#[test]
fn test_material_system_resolve_missing_parent() {
    let mut system = MaterialSystem::new();

    let instance_id = AssetId::from_u64(1);
    let instance = MaterialInstance::new(AssetId::from_u64(999)); // 不存在的父材质
    system.add_instance(instance_id, instance);

    let result = system.resolve_instance(instance_id);
    assert!(result.is_err());
}

#[test]
fn test_material_system_clear() {
    let mut system = MaterialSystem::new();

    system.add_material(AssetId::from_u64(1), Material::new());
    system.add_instance(
        AssetId::from_u64(2),
        MaterialInstance::new(AssetId::from_u64(1)),
    );

    assert_eq!(system.material_count(), 1);
    assert_eq!(system.instance_count(), 1);

    system.clear();

    assert_eq!(system.material_count(), 0);
    assert_eq!(system.instance_count(), 0);
}

#[test]
fn test_instance_apply_to_properties() {
    let parent_id = AssetId::from_u64(1);
    let mut instance = MaterialInstance::new(parent_id);

    instance.override_float("metallic", 0.8);
    instance.override_float("roughness", 0.3);
    instance.override_vec4("albedo", [1.0, 0.0, 0.0, 1.0]);

    let mut properties = MaterialProperties::new();
    instance.apply_to_properties(&mut properties);

    assert_eq!(properties.metallic, 0.8);
    assert_eq!(properties.roughness, 0.3);
    assert_eq!(properties.albedo, [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn test_material_system_get_mut() {
    let mut system = MaterialSystem::new();
    let material_id = AssetId::from_u64(1);
    let material = Material::new();

    system.add_material(material_id, material);

    if let Some(mat) = system.get_material_mut(material_id) {
        mat.properties.metallic = 0.9;
    }

    let mat = system.get_material(material_id).unwrap();
    assert_eq!(mat.properties.metallic, 0.9);
}

#[test]
fn test_instance_get_mut() {
    let mut system = MaterialSystem::new();
    let parent_id = AssetId::from_u64(1);
    let instance_id = AssetId::from_u64(2);
    let instance = MaterialInstance::new(parent_id);

    system.add_instance(instance_id, instance);

    if let Some(inst) = system.get_instance_mut(instance_id) {
        inst.override_float("metallic", 0.7);
    }

    let inst = system.get_instance(instance_id).unwrap();
    assert!(inst.get_override("metallic").is_some());
}
