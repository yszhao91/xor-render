//! 静态阴影缓存准入；无法证明稳定时必须保留逐帧绘制。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) enum ShadowCacheBypass {
    Dynamic,
    UnstableTexture,
}

pub(in crate::canvas_wgpu::scene) fn bypass_reason(
    dynamic: bool,
    textures_stable: bool,
) -> Option<ShadowCacheBypass> {
    if dynamic {
        Some(ShadowCacheBypass::Dynamic)
    } else if !textures_stable {
        Some(ShadowCacheBypass::UnstableTexture)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deformation_and_unstable_alpha_sources_never_enter_static_cache() {
        assert_eq!(bypass_reason(false, true), None);
        assert_eq!(bypass_reason(true, true), Some(ShadowCacheBypass::Dynamic));
        assert_eq!(
            bypass_reason(false, false),
            Some(ShadowCacheBypass::UnstableTexture)
        );
        assert_eq!(
            bypass_reason(true, false),
            Some(ShadowCacheBypass::Dynamic),
            "形变优先诊断，且任何一类不可缓存都不允许命中"
        );
    }
}
