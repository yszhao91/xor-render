//! 只从实际Device冻结授权与限额；能力快照不充当跨设备资源身份。

#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu) struct TextureDeviceProfile {
    limits: wgpu::Limits,
    features: wgpu::Features,
}
impl TextureDeviceProfile {
    pub(in crate::canvas_wgpu) fn from_device(device: &wgpu::Device) -> Self {
        Self {
            limits: device.limits(),
            features: device.features(),
        }
    }
    pub(in crate::canvas_wgpu) fn limits(&self) -> &wgpu::Limits {
        &self.limits
    }
    pub(super) fn bc7_enabled(&self) -> bool {
        self.features
            .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
            && [
                wgpu::TextureFormat::Bc7RgbaUnorm,
                wgpu::TextureFormat::Bc7RgbaUnormSrgb,
            ]
            .iter()
            .all(|format| {
                let profile = format.guaranteed_format_features(self.features);
                profile
                    .allowed_usages
                    .contains(wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST)
                    && profile
                        .flags
                        .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE)
            })
    }
    /// 仅纯CPU合同能构造模拟能力；生产不能从Adapter或任意bool盖章。
    #[cfg(test)]
    pub(super) fn for_test(limits: wgpu::Limits, bc7: bool) -> Self {
        Self {
            limits,
            features: if bc7 {
                wgpu::Features::TEXTURE_COMPRESSION_BC
            } else {
                wgpu::Features::empty()
            },
        }
    }
}
