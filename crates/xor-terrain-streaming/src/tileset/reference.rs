//! 清单 extras 的来源身份；不猜测别名，也不将未知来源默认成地球坐标。
use serde::Deserialize;

/// 来源方显式声明，保留原始身份字符串以供作者合同精确核验。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TilesetReference {
    pub frame: String,
    pub unit: String,
}

#[derive(Deserialize, Default)]
pub(super) struct ReferenceExtras {
    pub(super) xor_page_coverage_v1: Option<super::pages::Coverage>,
    #[serde(default, deserialize_with = "declared_string")]
    frame: Option<String>,
    #[serde(default, deserialize_with = "declared_surface")]
    pub(super) xor_closed_surface_v1: Option<ClosedSurface>,
    #[serde(default, deserialize_with = "declared_string")]
    unit: Option<String>,
}

fn declared_string<'de, D: serde::Deserializer<'de>>(
    decoder: D,
) -> Result<Option<String>, D::Error> {
    String::deserialize(decoder).map(Some)
}

impl ReferenceExtras {
    pub(super) fn checked(self) -> Result<Option<TilesetReference>, String> {
        match (self.frame, self.unit) {
            (None, None) => Ok(None),
            (Some(frame), Some(unit)) => {
                if frame.trim().is_empty()
                    || frame.len() > 256
                    || frame.chars().any(char::is_control)
                {
                    return Err("瓦片参考系身份为空或无效".into());
                }
                if unit != "m" {
                    return Err("3D Tiles 世界长度必须显式使用 m".into());
                }
                Ok(Some(TilesetReference { frame, unit }))
            }
            _ => Err("瓦片来源必须同时声明 extras.frame 与 extras.unit".into()),
        }
    }
}

/// 来源须逐面验证以固连原点为球心的内球、封闭切面和覆盖所有后代的世界包围球。
/// 保护区含近场屏外投影物，宿主超过已验证阴影距离时须回退全覆盖。
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClosedSurface {
    pub opaque_radius_m: f64,
    pub keep_near_m: f64,
    pub max_shadow_distance_m: f64,
    /// 决定投影深度范围的边界节点（含非根祖先），先序索引只在本清单内有效。
    pub shadow_extents: Vec<usize>,
    /// 叶子三角形离线分组的包围球并集，每球为固连 [x,y,z,r]，均以 m 计。
    pub leaf_spheres_m: std::collections::BTreeMap<usize, Vec<[f64; 4]>>,
}

fn declared_surface<'de, D: serde::Deserializer<'de>>(
    decoder: D,
) -> Result<Option<ClosedSurface>, D::Error> {
    ClosedSurface::deserialize(decoder).map(Some)
}

impl ClosedSurface {
    pub(super) fn validate(
        &self,
        tree: &rcmg_spatial::tile_hierarchy::TileHierarchy,
    ) -> Result<(), String> {
        let nodes = tree.nodes();
        let root = &nodes[tree.root()];
        if self.shadow_extents.len() > 64
            || self
                .shadow_extents
                .iter()
                .any(|&i| i >= nodes.len() || i == tree.root())
            || self.shadow_extents.windows(2).any(|w| w[0] >= w[1])
        {
            return Err("投影范围依赖须为有序且不重复的有效非根节点".into());
        }
        for (&i, spheres) in &self.leaf_spheres_m {
            if i >= nodes.len()
                || !nodes[i].children.is_empty()
                || !(1..=32).contains(&spheres.len())
                || spheres
                    .iter()
                    .any(|s| s[3] <= 0. || !s.iter().all(|x| x.is_finite()))
            {
                return Err("叶片覆盖球无效或单块超过 32 个".into());
            }
        }
        let [x, y, z] = root.center;
        if !self.opaque_radius_m.is_finite()
            || self.opaque_radius_m <= 0.
            || x.hypot(y).hypot(z) + self.opaque_radius_m > root.radius
            || !self.keep_near_m.is_finite()
            || !self.max_shadow_distance_m.is_finite()
            || self.max_shadow_distance_m < 0.
            || self.keep_near_m < self.max_shadow_distance_m
        {
            return Err("封闭表面的内球或投影保护范围无效（m）".into());
        }
        Ok(())
    }
}
