//! 对象、几何样式与材质绑定的公共数据合同。
use crate::production::{RenderMaterialSurface, RenderMaterialTextures};
use std::sync::Arc;

/// Canvas 的领域无关几何显示样式。
///
/// 样式只改变 GPU 绘制 pass，不属于场景资产，也不得触发几何重建。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CanvasDisplayStyle {
    /// 仅绘制兼容性边线，不依赖 `POLYGON_MODE_LINE` 设备特性。
    Wireframe,
    /// 绘制着色面，并保留选择与预选轮廓。
    Shaded,
    /// 绘制着色面及全部几何三角边线。
    #[default]
    ShadedEdges,
}

/// Canvas 内置基础几何体。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CanvasSceneShape {
    Cube,
    Sphere,
    Plane,
}

/// 对象的材质槽和未绑定资产时使用的内联材质。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CanvasMaterialBinding {
    /// 显式选择内联材质；保留作者槽引用，但不让模型默认材质盖掉属性编辑。
    #[serde(default, skip_serializing_if = "is_false")]
    pub use_inline: bool,
    /// 索引与网格材质槽一致；缺失槽回退到网格默认材质或内联材质。
    pub slots: Vec<String>,
    pub inline_surface: RenderMaterialSurface,
    pub inline_textures: RenderMaterialTextures,
    /// 与use_inline同源选择；None不声明图，Disabled显式恢复内建。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inline_graph: Option<xor_asset::MaterialGraphOverride>,
    /// 双面不透明PBR的底色贴图A为方向光漫透比例。零保留原反射，几何覆盖与投影不变。
    #[serde(default, skip_serializing_if = "is_false")]
    pub thin_diffuse_from_alpha: bool,
}

impl Default for CanvasMaterialBinding {
    fn default() -> Self {
        Self {
            use_inline: false,
            slots: Vec::new(),
            inline_surface: RenderMaterialSurface {
                base_color: [0.65, 0.70, 0.78, 1.0],
                ..RenderMaterialSurface::default()
            },
            inline_textures: RenderMaterialTextures::default(),
            inline_graph: None,
            thin_diffuse_from_alpha: false,
        }
    }
}

/// 一次 Canvas 场景渲染所需的单个对象快照。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(bound(deserialize = "Coordinate: serde::Deserialize<'de>"))]
pub struct CanvasSceneObject<Coordinate = f32> {
    pub id: String,
    /// 对象所属的渲染可见层；旧场景属于第一层。
    #[serde(default = "super::CanvasLayerMask::default_object")]
    pub layers: super::CanvasLayerMask,
    /// 对象光照所属层；与相机可见层独立，零不隐藏对象。
    #[serde(default = "super::CanvasLayerMask::default_object")]
    pub lighting_layers: super::CanvasLayerMask,
    pub shape: CanvasSceneShape,
    /// 可选的导入网格；缺失或不可用时使用 `shape` 基础几何体。
    pub mesh_asset: Option<String>,
    /// 可选的世界空间拾取轨迹。一个采样点表示点语义，两个以上采样点表示折线语义；
    /// 点和曲线对象只按该轨迹的屏幕空间容差命中，不使用基础几何体近似包围体。
    #[serde(default)]
    pub pick_path: Vec<[Coordinate; 3]>,
    /// 可选的对象局部空间精确拾取三角面。不可变数据使用共享所有权，
    /// 装配实例只保存位姿和共享引用，不复制完整三角网格。
    #[serde(default)]
    pub pick_triangles: Arc<Vec<[[f32; 3]; 3]>>,
    /// 当前交互模式下是否允许被拾取；渲染可见性与可选择性相互独立。
    #[serde(default = "default_selectable")]
    pub selectable: bool,
    /// 表面、选择代理和纯显示反馈明确分工；旧对象默认保留真实表面资格。
    #[serde(
        default,
        skip_serializing_if = "super::CanvasInteractionRole::is_surface"
    )]
    pub interaction_role: super::CanvasInteractionRole,
    /// 工具作者轴与长度单位；不改对象作者TRS，不产生第二份世界位置。
    #[serde(default, skip_serializing_if = "super::CanvasGizmoBasis::is_identity")]
    pub gizmo_basis: super::CanvasGizmoBasis,
    pub position: [Coordinate; 3],
    /// 欧拉角，单位为度，依次绕 X/Y/Z 轴旋转。
    pub rotation_degrees: [f32; 3],
    pub scale: [f32; 3],
    pub material: CanvasMaterialBinding,
    /// 同Ready外部bake的receiver关联；None保旧无费用语义。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lightmap: Option<super::CanvasLightmapBinding>,
    /// 原网格/实例共用的有限内建风；缺省保持旧无风资源语义。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wind: Option<super::CanvasWindParameters>,
    pub visible: bool,
    /// 是否提交 GPU 绘制；关闭后仍可作为可见、可选择的拾取代理。
    #[serde(default = "default_selectable")]
    pub renderable: bool,
    pub cast_shadows: bool,
    /// 默认沿相机可见性投影；隐藏投影必须显式选择，关闭 renderable 仍不保留几何。
    #[serde(default)]
    pub shadow_caster_policy: super::CanvasShadowCasterPolicy,
    pub selected: bool,
    /// 对象预选/悬停；不占用PBR发光参数，也不改变Alpha覆盖。
    #[serde(default)]
    pub hovered: bool,
}

impl CanvasSceneObject {
    pub fn new(id: impl Into<String>, shape: CanvasSceneShape) -> Self {
        Self {
            id: id.into(),
            layers: super::CanvasLayerMask::DEFAULT_OBJECT,
            lighting_layers: super::CanvasLayerMask::DEFAULT_OBJECT,
            shape,
            mesh_asset: None,
            pick_path: Vec::new(),
            pick_triangles: Arc::new(Vec::new()),
            selectable: true,
            interaction_role: super::CanvasInteractionRole::default(),
            gizmo_basis: Default::default(),
            position: [0.0; 3],
            rotation_degrees: [0.0; 3],
            scale: [1.0; 3],
            material: CanvasMaterialBinding::default(),
            lightmap: None,
            wind: None,
            visible: true,
            renderable: true,
            cast_shadows: true,
            shadow_caster_policy: super::CanvasShadowCasterPolicy::default(),
            selected: false,
            hovered: false,
        }
    }

    /// 渲染几何与空间边界的共同保留规则，不代表主画面或阴影已通过 GPU 筛选。
    pub const fn keeps_render_geometry(&self) -> bool {
        self.shadow_caster_policy
            .keeps_geometry(self.visible, self.renderable, self.cast_shadows)
    }
}

const fn default_selectable() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_snapshot_and_delta_default_to_no_hover() {
        let object = CanvasSceneObject::new("legacy", CanvasSceneShape::Cube);
        let mut json = serde_json::to_value(&object).unwrap();
        json.as_object_mut().unwrap().remove("hovered");
        assert!(json.get("interaction_role").is_none());
        let restored: CanvasSceneObject = serde_json::from_value(json).unwrap();
        assert_eq!(restored, object);
        let delta: super::super::CanvasInstanceUpdate =
            serde_json::from_str(r#"{"object_id":"legacy","selected":true}"#).unwrap();
        assert_eq!(delta.hovered, None);
        let mut hovered = object;
        hovered.hovered = true;
        hovered.interaction_role = super::super::CanvasInteractionRole::VisualFeedback;
        assert_eq!(
            serde_json::from_str::<CanvasSceneObject>(&serde_json::to_string(&hovered).unwrap())
                .unwrap(),
            hovered
        );
    }
}

impl CanvasMaterialBinding {
    /// 主图、阴影、LOD和依赖闭包共用的唯一来源选择。空作者槽保持旧内联语义。
    pub fn selected_key<'a>(
        &'a self,
        slot: usize,
        mesh_default: Option<&'a str>,
    ) -> Option<&'a str> {
        if self.use_inline {
            None
        } else {
            self.slots
                .get(slot)
                .map(String::as_str)
                .or(mesh_default)
                .filter(|key| !key.is_empty())
        }
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[cfg(test)]
#[path = "objects/material_binding_tests.rs"]
mod material_binding_tests;
