/// 材质系统管理器
///
/// 提供材质实例化、参数覆盖和材质管理功能
use crate::material::{Material, MaterialProperties};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use xor_asset::AssetId;
use xor_base::XorResult;

/// 材质参数值
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MaterialParameterValue {
    /// 浮点数
    Float(f32),
    /// 二维向量
    Vec2([f32; 2]),
    /// 三维向量
    Vec3([f32; 3]),
    /// 四维向量
    Vec4([f32; 4]),
    /// 整数
    Int(i32),
    /// 布尔值
    Bool(bool),
    /// 纹理引用
    Texture(AssetId),
}

/// 材质实例
///
/// 材质实例允许基于父材质创建变体，只覆盖部分参数
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaterialInstance {
    /// 父材质 ID
    pub parent: AssetId,
    /// 参数覆盖
    pub parameter_overrides: HashMap<String, MaterialParameterValue>,
}

impl MaterialInstance {
    /// 创建新的材质实例
    pub fn new(parent: AssetId) -> Self {
        Self {
            parent,
            parameter_overrides: HashMap::new(),
        }
    }

    /// 覆盖浮点参数
    pub fn override_float(&mut self, name: impl Into<String>, value: f32) {
        self.parameter_overrides
            .insert(name.into(), MaterialParameterValue::Float(value));
    }

    /// 覆盖向量参数
    pub fn override_vec3(&mut self, name: impl Into<String>, value: [f32; 3]) {
        self.parameter_overrides
            .insert(name.into(), MaterialParameterValue::Vec3(value));
    }

    /// 覆盖向量参数
    pub fn override_vec4(&mut self, name: impl Into<String>, value: [f32; 4]) {
        self.parameter_overrides
            .insert(name.into(), MaterialParameterValue::Vec4(value));
    }

    /// 覆盖纹理参数
    pub fn override_texture(&mut self, name: impl Into<String>, texture: AssetId) {
        self.parameter_overrides
            .insert(name.into(), MaterialParameterValue::Texture(texture));
    }

    /// 获取参数覆盖
    pub fn get_override(&self, name: &str) -> Option<&MaterialParameterValue> {
        self.parameter_overrides.get(name)
    }

    /// 应用覆盖到材质属性
    pub fn apply_to_properties(&self, properties: &mut MaterialProperties) {
        // 应用 albedo 覆盖
        if let Some(MaterialParameterValue::Vec4(color)) = self.get_override("albedo") {
            properties.albedo = *color;
        }

        // 应用 metallic 覆盖
        if let Some(MaterialParameterValue::Float(metallic)) = self.get_override("metallic") {
            properties.metallic = *metallic;
        }

        // 应用 roughness 覆盖
        if let Some(MaterialParameterValue::Float(roughness)) = self.get_override("roughness") {
            properties.roughness = *roughness;
        }

        // 应用 emissive 覆盖
        if let Some(MaterialParameterValue::Vec3(emissive)) = self.get_override("emissive") {
            properties.emissive = *emissive;
        }

        // 应用纹理覆盖
        if let Some(MaterialParameterValue::Texture(tex)) = self.get_override("albedo_texture") {
            properties.albedo_texture = Some(tex.as_u64());
        }

        if let Some(MaterialParameterValue::Texture(tex)) = self.get_override("normal_texture") {
            properties.normal_texture = Some(tex.as_u64());
        }

        if let Some(MaterialParameterValue::Texture(tex)) =
            self.get_override("metallic_roughness_texture")
        {
            properties.metallic_roughness_texture = Some(tex.as_u64());
        }
    }
}

/// 材质系统
///
/// 管理材质和材质实例的生命周期
pub struct MaterialSystem {
    /// 材质存储
    materials: HashMap<AssetId, Material>,
    /// 材质实例存储
    instances: HashMap<AssetId, MaterialInstance>,
    /// 下一个材质 ID
    next_material_id: u64,
}

impl MaterialSystem {
    /// 创建新的材质系统
    pub fn new() -> Self {
        Self {
            materials: HashMap::new(),
            instances: HashMap::new(),
            next_material_id: 1,
        }
    }

    /// 添加材质
    pub fn add_material(&mut self, id: AssetId, material: Material) {
        self.materials.insert(id, material);
    }

    /// 创建新材质并返回 ID
    pub fn create_material(&mut self, material: Material) -> AssetId {
        let id = AssetId::from_u64(self.next_material_id);
        self.next_material_id += 1;
        self.materials.insert(id, material);
        id
    }

    /// 获取材质
    pub fn get_material(&self, id: AssetId) -> Option<&Material> {
        self.materials.get(&id)
    }

    /// 获取可变材质
    pub fn get_material_mut(&mut self, id: AssetId) -> Option<&mut Material> {
        self.materials.get_mut(&id)
    }

    /// 移除材质
    pub fn remove_material(&mut self, id: AssetId) -> Option<Material> {
        self.materials.remove(&id)
    }

    /// 添加材质实例
    pub fn add_instance(&mut self, id: AssetId, instance: MaterialInstance) {
        self.instances.insert(id, instance);
    }

    /// 创建新材质实例并返回 ID
    pub fn create_instance(&mut self, parent: AssetId) -> AssetId {
        let id = AssetId::from_u64(self.next_material_id);
        self.next_material_id += 1;
        let instance = MaterialInstance::new(parent);
        self.instances.insert(id, instance);
        id
    }

    /// 获取材质实例
    pub fn get_instance(&self, id: AssetId) -> Option<&MaterialInstance> {
        self.instances.get(&id)
    }

    /// 获取可变材质实例
    pub fn get_instance_mut(&mut self, id: AssetId) -> Option<&mut MaterialInstance> {
        self.instances.get_mut(&id)
    }

    /// 移除材质实例
    pub fn remove_instance(&mut self, id: AssetId) -> Option<MaterialInstance> {
        self.instances.remove(&id)
    }

    /// 解析材质实例为完整材质
    pub fn resolve_instance(&self, id: AssetId) -> XorResult<Material> {
        let instance = self
            .instances
            .get(&id)
            .ok_or_else(|| xor_base::XorError::message("Material instance not found"))?;

        let parent = self
            .materials
            .get(&instance.parent)
            .ok_or_else(|| xor_base::XorError::message("Parent material not found"))?;

        // 克隆父材质
        let mut material = parent.clone();

        // 应用参数覆盖
        instance.apply_to_properties(&mut material.properties);

        Ok(material)
    }

    /// 获取所有材质
    pub fn materials(&self) -> impl Iterator<Item = (&AssetId, &Material)> {
        self.materials.iter()
    }

    /// 获取所有材质实例
    pub fn instances(&self) -> impl Iterator<Item = (&AssetId, &MaterialInstance)> {
        self.instances.iter()
    }

    /// 清空所有材质和实例
    pub fn clear(&mut self) {
        self.materials.clear();
        self.instances.clear();
    }

    /// 获取材质数量
    pub fn material_count(&self) -> usize {
        self.materials.len()
    }

    /// 获取材质实例数量
    pub fn instance_count(&self) -> usize {
        self.instances.len()
    }
}

impl Default for MaterialSystem {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
