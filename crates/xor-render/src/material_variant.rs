use serde::{Deserialize, Serialize};
/// 材质变体和LOD系统
///
/// 提供材质变体管理和LOD自动选择功能
use std::collections::HashMap;
use xor_base::XorResult;

/// 材质变体标志
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MaterialVariantFlag {
    /// 使用顶点颜色
    UseVertexColor,
    /// 使用法线贴图
    UseNormalMap,
    /// 使用金属度粗糙度贴图
    UseMetallicRoughnessMap,
    /// 使用AO贴图
    UseAOMap,
    /// 使用自发光贴图
    UseEmissiveMap,
    /// 启用Alpha测试
    AlphaTest,
    /// 启用Alpha混合
    AlphaBlend,
    /// 双面渲染
    DoubleSided,
    /// 接收阴影
    ReceiveShadows,
    /// 投射阴影
    CastShadows,
}

/// 材质变体
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaterialVariant {
    /// 变体名称
    pub name: String,
    /// 变体标志集合
    pub flags: Vec<MaterialVariantFlag>,
    /// 着色器代码哈希（用于缓存）
    pub shader_hash: u64,
}

impl MaterialVariant {
    /// 创建新变体
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            flags: Vec::new(),
            shader_hash: 0,
        }
    }

    /// 添加标志
    pub fn add_flag(&mut self, flag: MaterialVariantFlag) {
        if !self.flags.contains(&flag) {
            self.flags.push(flag);
            self.update_hash();
        }
    }

    /// 移除标志
    pub fn remove_flag(&mut self, flag: MaterialVariantFlag) {
        self.flags.retain(|f| f != &flag);
        self.update_hash();
    }

    /// 检查是否有标志
    pub fn has_flag(&self, flag: MaterialVariantFlag) -> bool {
        self.flags.contains(&flag)
    }

    /// 更新着色器哈希
    fn update_hash(&mut self) {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        for flag in &self.flags {
            flag.hash(&mut hasher);
        }
        self.shader_hash = hasher.finish();
    }

    /// 生成着色器定义
    pub fn generate_shader_defines(&self) -> HashMap<String, String> {
        let mut defines = HashMap::new();

        for flag in &self.flags {
            let define_name = match flag {
                MaterialVariantFlag::UseVertexColor => "USE_VERTEX_COLOR",
                MaterialVariantFlag::UseNormalMap => "USE_NORMAL_MAP",
                MaterialVariantFlag::UseMetallicRoughnessMap => "USE_METALLIC_ROUGHNESS_MAP",
                MaterialVariantFlag::UseAOMap => "USE_AO_MAP",
                MaterialVariantFlag::UseEmissiveMap => "USE_EMISSIVE_MAP",
                MaterialVariantFlag::AlphaTest => "ALPHA_TEST",
                MaterialVariantFlag::AlphaBlend => "ALPHA_BLEND",
                MaterialVariantFlag::DoubleSided => "DOUBLE_SIDED",
                MaterialVariantFlag::ReceiveShadows => "RECEIVE_SHADOWS",
                MaterialVariantFlag::CastShadows => "CAST_SHADOWS",
            };
            defines.insert(define_name.to_string(), "1".to_string());
        }

        defines
    }
}

/// 材质LOD级别
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MaterialLodLevel {
    /// 最高质量
    High = 0,
    /// 中等质量
    Medium = 1,
    /// 低质量
    Low = 2,
    /// 最低质量
    VeryLow = 3,
}

impl MaterialLodLevel {
    /// 从距离计算LOD级别
    pub fn from_distance(distance: f32) -> Self {
        if distance < 10.0 {
            Self::High
        } else if distance < 50.0 {
            Self::Medium
        } else if distance < 100.0 {
            Self::Low
        } else {
            Self::VeryLow
        }
    }

    /// 获取纹理分辨率缩放因子
    pub fn texture_scale(&self) -> f32 {
        match self {
            Self::High => 1.0,
            Self::Medium => 0.5,
            Self::Low => 0.25,
            Self::VeryLow => 0.125,
        }
    }

    /// 是否应该禁用某些特性
    pub fn should_disable_feature(&self, flag: MaterialVariantFlag) -> bool {
        match self {
            Self::High => false,
            Self::Medium => matches!(flag, MaterialVariantFlag::UseAOMap),
            Self::Low => matches!(
                flag,
                MaterialVariantFlag::UseAOMap
                    | MaterialVariantFlag::UseEmissiveMap
                    | MaterialVariantFlag::UseNormalMap
            ),
            Self::VeryLow => matches!(
                flag,
                MaterialVariantFlag::UseAOMap
                    | MaterialVariantFlag::UseEmissiveMap
                    | MaterialVariantFlag::UseNormalMap
                    | MaterialVariantFlag::UseMetallicRoughnessMap
            ),
        }
    }
}

/// 材质变体管理器
pub struct MaterialVariantManager {
    /// 变体缓存
    variants: HashMap<u64, MaterialVariant>,
    /// 变体使用统计
    usage_stats: HashMap<u64, usize>,
}

impl MaterialVariantManager {
    /// 创建新的变体管理器
    pub fn new() -> Self {
        Self {
            variants: HashMap::new(),
            usage_stats: HashMap::new(),
        }
    }

    /// 获取或创建变体
    pub fn get_or_create_variant(
        &mut self,
        flags: &[MaterialVariantFlag],
        lod: MaterialLodLevel,
    ) -> XorResult<&MaterialVariant> {
        // 根据LOD级别过滤标志
        let filtered_flags: Vec<_> = flags
            .iter()
            .filter(|flag| !lod.should_disable_feature(**flag))
            .copied()
            .collect();

        // 创建临时变体以计算哈希
        let mut temp_variant = MaterialVariant::new("temp");
        for flag in &filtered_flags {
            temp_variant.add_flag(*flag);
        }

        let hash = temp_variant.shader_hash;

        // 如果变体不存在，创建它
        if let std::collections::hash_map::Entry::Vacant(e) = self.variants.entry(hash) {
            let name = format!("variant_{:016x}", hash);
            let mut variant = MaterialVariant::new(name);
            for flag in filtered_flags {
                variant.add_flag(flag);
            }
            e.insert(variant);
            self.usage_stats.insert(hash, 0);
        }

        // 更新使用统计
        *self.usage_stats.get_mut(&hash).unwrap() += 1;

        Ok(self.variants.get(&hash).unwrap())
    }

    /// 获取变体
    pub fn get_variant(&self, hash: u64) -> Option<&MaterialVariant> {
        self.variants.get(&hash)
    }

    /// 清理未使用的变体
    pub fn cleanup_unused(&mut self, min_usage: usize) {
        let to_remove: Vec<_> = self
            .usage_stats
            .iter()
            .filter(|(_, &count)| count < min_usage)
            .map(|(hash, _)| *hash)
            .collect();

        for hash in to_remove {
            self.variants.remove(&hash);
            self.usage_stats.remove(&hash);
        }
    }

    /// 重置使用统计
    pub fn reset_stats(&mut self) {
        for count in self.usage_stats.values_mut() {
            *count = 0;
        }
    }

    /// 获取变体数量
    pub fn variant_count(&self) -> usize {
        self.variants.len()
    }

    /// 获取使用统计
    pub fn get_usage(&self, hash: u64) -> usize {
        self.usage_stats.get(&hash).copied().unwrap_or(0)
    }
}

impl Default for MaterialVariantManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
