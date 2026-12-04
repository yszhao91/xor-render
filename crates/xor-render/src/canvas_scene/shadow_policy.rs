//! 对象投影政策；相机可见层与作者隐藏只有显式选择时才可被阴影绕过。

/// 对象参与阴影的可见性政策；删除、不可渲染及关闭投影仍始终生效。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CanvasShadowCasterPolicy {
    /// 默认保留相机可见层与作者可见性约束。
    #[default]
    CameraVisible,
    /// 可见对象投影忽略相机可见层；不允许作者隐藏对象投影。
    IgnoreCameraLayers,
    /// 显式允许作者隐藏对象投影，并忽略相机可见层。
    CastWhenHidden,
}

impl CanvasShadowCasterPolicy {
    /// 属性、存档和自动化入口共享严格政策名。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CameraVisible => "camera_visible",
            Self::IgnoreCameraLayers => "ignore_camera_layers",
            Self::CastWhenHidden => "cast_when_hidden",
        }
    }
    /// 已保留几何的元数据标志；整数位不复用交互、光照层或浮点通道。
    pub const fn metadata_flags(self, visible: bool) -> u32 {
        let policy = match self {
            Self::CameraVisible => 0,
            Self::IgnoreCameraLayers => 2,
            Self::CastWhenHidden => 2 | 4,
        };
        policy | if visible { 0 } else { 1 }
    }

    /// 非默认政策只用于是否需要独立投影目录，不替代实际投影资格判断。
    pub const fn is_opt_in(self) -> bool {
        !matches!(self, Self::CameraVisible)
    }

    /// CPU 装配与边界共享保留规则；隐藏对象必须同时显式允许并开启投影。
    pub const fn keeps_geometry(self, visible: bool, renderable: bool, cast_shadows: bool) -> bool {
        renderable && (visible || (matches!(self, Self::CastWhenHidden) && cast_shadows))
    }
}

impl std::str::FromStr for CanvasShadowCasterPolicy {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "camera_visible" => Ok(Self::CameraVisible),
            "ignore_camera_layers" => Ok(Self::IgnoreCameraLayers),
            "cast_when_hidden" => Ok(Self::CastWhenHidden),
            _ => Err("未知阴影投影政策"),
        }
    }
}

#[cfg(test)]
mod tests;
