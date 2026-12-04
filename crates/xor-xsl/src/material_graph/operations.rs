//! 固定原材质输入与节点操作；不存在任意binding或代码字符串。
use super::{MaterialGraphValue, MaterialGraphValueType};
use serde::{Deserialize, Serialize};
mod dependencies;

/// 原15槽唯一序号，与生产纹理目录前缀保持一致。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterialGraphTextureSlot {
    BaseColor,
    Normal,
    MetallicRoughness,
    Occlusion,
    Emissive,
    ClearcoatFactor,
    ClearcoatRoughness,
    ClearcoatNormal,
    SpecularFactor,
    SpecularColor,
    Transmission,
    VolumeThickness,
    Anisotropy,
    SheenColor,
    SheenRoughness,
}
impl MaterialGraphTextureSlot {
    /// 真实固定纹理槽序号，不创建新的图像或角色用途。
    pub const fn ordinal(self) -> u32 {
        match self {
            Self::BaseColor => 0,
            Self::Normal => 1,
            Self::MetallicRoughness => 2,
            Self::Occlusion => 3,
            Self::Emissive => 4,
            Self::ClearcoatFactor => 5,
            Self::ClearcoatRoughness => 6,
            Self::ClearcoatNormal => 7,
            Self::SpecularFactor => 8,
            Self::SpecularColor => 9,
            Self::Transmission => 10,
            Self::VolumeThickness => 11,
            Self::Anisotropy => 12,
            Self::SheenColor => 13,
            Self::SheenRoughness => 14,
        }
    }
}

/// 原材质作者参数；不申请任意新增UB或逐对象程序。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterialGraphParameter {
    BaseColor,
    Metallic,
    Roughness,
    EmissiveColor,
    EmissiveStrength,
    OcclusionStrength,
    SpecularFactor,
    SpecularColor,
    Ior,
}
impl MaterialGraphParameter {
    /// 与原材质数据银行一致的固定参数类型。
    pub fn value_type(self) -> MaterialGraphValueType {
        let parameter = self.descriptor().parameter.expect("图参数具有raw角色");
        MaterialGraphValueType::from_material_type(parameter.value_type)
    }
    /// 原有Graph协议枚举到唯一作者目录的必要适配，不在这里重复类型/位置表。
    pub fn descriptor(self) -> &'static crate::MaterialFieldDescriptor {
        let name = match self {
            Self::BaseColor => "base_color",
            Self::Metallic => "metallic",
            Self::Roughness => "roughness",
            Self::EmissiveColor => "emissive_color",
            Self::EmissiveStrength => "emissive_strength",
            Self::OcclusionStrength => "occlusion_strength",
            Self::SpecularFactor => "specular_factor",
            Self::SpecularColor => "specular_color",
            Self::Ior => "ior",
        };
        crate::material_field(name).expect("Graph固定参数均由共同目录声明")
    }
}

/// 所有节点均无分支；Sample的坐标为原UV，slot affine/Grad由GPU统一恰好施一次。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum MaterialGraphOperation {
    Constant {
        value: MaterialGraphValue,
    },
    Parameter {
        parameter: MaterialGraphParameter,
    },
    Uv {
        tex_coord: u8,
    },
    /// None沿原槽坐标；Some引用Vec2节点，返回真实解码RGBA。
    Sample {
        slot: MaterialGraphTextureSlot,
        uv: Option<u32>,
    },
    Add {
        a: u32,
        b: u32,
    },
    Subtract {
        a: u32,
        b: u32,
    },
    Multiply {
        a: u32,
        b: u32,
    },
    Divide {
        a: u32,
        b: u32,
    },
    /// 原生着色数学内建；不是Python运行时函数。
    Math {
        function: MaterialGraphMath,
        input: u32,
    },
    Dot {
        a: u32,
        b: u32,
    },
    /// 标量比较产生精确0/1掩码；并非GPU分支或新的布尔存储ABI。
    CompareMask {
        comparison: MaterialGraphComparison,
        a: u32,
        b: u32,
    },
    /// 纯表达式选择，两侧依赖均计费和求值，非惰性控制流。
    Select {
        mask: u32,
        accept: u32,
        reject: u32,
    },
    Mix {
        a: u32,
        b: u32,
        factor: u32,
    },
    Clamp {
        value: u32,
        minimum: u32,
        maximum: u32,
    },
    Swizzle {
        input: u32,
        #[serde(deserialize_with = "super::bounded_serde::components")]
        components: Vec<u8>,
    },
    Splat {
        input: u32,
        width: u8,
    },
    /// 新操作追加于原操作之后；正式wire仍以kind字符串JSON编码，不使用声明序号。
    /// 三层地表权重：斜坡/高度范围和米制宏观尺度均来自可编辑常量节点。
    TerrainWeights {
        slope: u32,
        height: u32,
        macro_scale: u32,
    },
    /// 正式2×2带环绕边框atlas的前三层；每层世界三平面采样，不复用光学槽。
    TerrainSample {
        slot: MaterialGraphTextureSlot,
        weights: u32,
        meters_per_tile: u32,
        gutter_fraction: f32,
    },
    /// 单层三平面ARM只采一次；RGB是PBR，Alpha是显式线性微高度。
    TerrainArmSample {
        layer: u8,
        meters_per_tile: u32,
        gutter_fraction: f32,
    },
    /// 同三个ARM节点的微高度权重；强度/过渡为有限常量，不代表世界海拔。
    TerrainHeightWeights {
        weights: u32,
        arm_samples: [u32; 3],
        strength: u32,
        transition: u32,
    },
    /// 两档世界尺度调制线性反照率，尺度和强度均为可编辑的Vec2常量。
    TerrainColorVariation {
        color: u32,
        scales_m: u32,
        strengths: u32,
    },
    /// 复用微高度权重已经读取的ARM RGB，不能隐式再采纹理。
    TerrainArmBlend {
        weights: u32,
        arm_samples: [u32; 3],
    },
}

/// 同一比较合同供XSL和原作者图使用；只比较浮点标量。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterialGraphComparison {
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

/// 可跨前端复用的数学语义，后端映射到实际GPU内建。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterialGraphMath {
    Abs,
    Floor,
    Fract,
    Sin,
    Cos,
    Sqrt,
    Exp,
    Log,
    Normalize,
    Length,
}
