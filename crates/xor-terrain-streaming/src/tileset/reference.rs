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
    #[serde(default, deserialize_with = "declared_string")]
    frame: Option<String>,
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
