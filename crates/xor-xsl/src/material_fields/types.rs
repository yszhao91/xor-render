//! 字段角色按各自ABI位置和类型区分；base_color原参数RGBA与有效输出RGB不同。
use crate::MaterialParameterType;
use serde::{Deserialize, Serialize};

/// Graph/Python/Native共享同一有限输出身份，历史六项不改名或重排。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterialSurfaceField {
    BaseColor,
    Metallic,
    Roughness,
    Emissive,
    Occlusion,
    NormalWorld,
    SpecularFactor,
    SpecularColor,
    Ior,
}
impl MaterialSurfaceField {
    /// 九个已实现端口，顺序与Surface函数值ABI一致。
    pub const ALL: [Self; 9] = [
        Self::BaseColor,
        Self::Metallic,
        Self::Roughness,
        Self::Emissive,
        Self::Occlusion,
        Self::NormalWorld,
        Self::SpecularFactor,
        Self::SpecularColor,
        Self::Ior,
    ];
    /// 身份到名称/类型/位置的投影只查询唯一目录，不再维护第二份映射。
    pub fn descriptor(self) -> &'static MaterialFieldDescriptor {
        super::material_fields()
            .iter()
            .find(|field| field.surface.is_some_and(|surface| surface.field == self))
            .expect("内建表面身份均在共同目录声明")
    }
}
/// 一个角色的函数值Struct位置与明确类型；不是序列化枚举ordinal。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaterialFieldLocation {
    pub index: usize,
    pub value_type: MaterialParameterType,
}
/// 仅有效输出具有connected位；原始参数读不创建连接或改变光学存在状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaterialSurfaceLocation {
    pub field: MaterialSurfaceField,
    pub location: MaterialFieldLocation,
}
impl MaterialSurfaceLocation {
    /// 固定输出位置0..8对应bits1..256，避免位置与bit两份状态漂移。
    pub const fn connected_bit(self) -> u32 {
        1u32 << self.location.index
    }
}
/// 同一作者名称可同时有raw与effective角色；类型和位置分别保真。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaterialFieldDescriptor {
    pub name: &'static str,
    pub parameter: Option<MaterialFieldLocation>,
    pub surface: Option<MaterialSurfaceLocation>,
}
