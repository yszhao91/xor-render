//! 图只保存节点引用；端口语义/位置/类型统一查公共字段目录。
use crate::MaterialSurfaceField as Field;
use serde::{Deserialize, Serialize};

/// 最终有效表面；未连接保持原值，显式零不等于缺少连接。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MaterialGraphSurfaceOutput {
    pub base_color: Option<u32>,
    pub metallic: Option<u32>,
    pub roughness: Option<u32>,
    pub emissive: Option<u32>,
    pub occlusion: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normal_world: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub specular_factor: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub specular_color: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ior: Option<u32>,
}
impl MaterialGraphSurfaceOutput {
    /// Renderer/编译器按共同端口身份读取节点，不复制九端口对应关系。
    pub fn node(&self, field: Field) -> Option<u32> {
        match field {
            Field::BaseColor => self.base_color,
            Field::Metallic => self.metallic,
            Field::Roughness => self.roughness,
            Field::Emissive => self.emissive,
            Field::Occlusion => self.occlusion,
            Field::NormalWorld => self.normal_world,
            Field::SpecularFactor => self.specular_factor,
            Field::SpecularColor => self.specular_color,
            Field::Ior => self.ior,
        }
    }
    /// 可达性、类型校验与remap使用相同投影；不新增图目录/缓存。
    pub fn nodes(&self) -> impl Iterator<Item = (Field, Option<u32>)> + '_ {
        Field::ALL
            .into_iter()
            .map(|field| (field, self.node(field)))
    }
    pub(super) fn node_mut(&mut self, field: Field) -> &mut Option<u32> {
        match field {
            Field::BaseColor => &mut self.base_color,
            Field::Metallic => &mut self.metallic,
            Field::Roughness => &mut self.roughness,
            Field::Emissive => &mut self.emissive,
            Field::Occlusion => &mut self.occlusion,
            Field::NormalWorld => &mut self.normal_world,
            Field::SpecularFactor => &mut self.specular_factor,
            Field::SpecularColor => &mut self.specular_color,
            Field::Ior => &mut self.ior,
        }
    }
    pub(super) fn remap(&self, mut map: impl FnMut(u32) -> u32) -> Self {
        let mut output = Self::default();
        for (field, node) in self.nodes() {
            *output.node_mut(field) = node.map(&mut map);
        }
        output
    }
}
