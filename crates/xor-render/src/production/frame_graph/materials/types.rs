//! 共同准入的当前／未来纯语义目录，不携带尚未创建资源的allocation id。
use super::MaterialGraphSurfaceSampling;
use std::sync::Arc;

/// 后端无关的实际格式；无wgpu feature的帧图同样可描述压缩资源。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum MaterialGraphTextureFormat {
    Rgba8Unorm,
    Rgba16Float,
    Rgba8UnormSrgb,
    Bc7RgbaUnorm,
    Bc7RgbaUnormSrgb,
}

impl MaterialGraphTextureFormat {
    /// BC7 每个4×4块16字节，包含最小mip块；不使用虚构的每像素字节数。
    pub const fn is_bc7(self) -> bool {
        matches!(self, Self::Bc7RgbaUnorm | Self::Bc7RgbaUnormSrgb)
    }
}

/// 真实Texture descriptor与作者来源；尾链第零层不再等于作者第零层。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialGraphTexture {
    pub key: String,
    pub source_revision: u64,
    pub first_source_mip: u32,
    pub extent: [u32; 2],
    pub mip_count: u32,
    pub format: MaterialGraphTextureFormat,
    /// 仅实际BC7格式持有派生payload摘要；RGBA与固定回退纹理均为None。
    pub derived_payload_digest: Option<[u8; 32]>,
}

impl MaterialGraphTexture {
    /// 实际格式逐层逻辑容量；不包含上传padding或驱动heap开销。
    pub fn logical_bytes(&self) -> Option<u64> {
        (0..self.mip_count).try_fold(0_u64, |total, level| {
            let width = u64::from(self.extent[0].checked_shr(level)?.max(1));
            let height = u64::from(self.extent[1].checked_shr(level)?.max(1));
            let bytes = if self.format.is_bc7() {
                width
                    .div_ceil(4)
                    .checked_mul(height.div_ceil(4))?
                    .checked_mul(16)?
            } else {
                width.checked_mul(height)?.checked_mul(
                    if self.format == MaterialGraphTextureFormat::Rgba16Float {
                        8
                    } else {
                        4
                    },
                )?
            };
            total.checked_add(bytes)
        })
    }
}

/// 两个实际准入域的共享目录及冷Mask来源；stable比较Arc不扫描资源或批次。
/// 采样行是实际288B Uniform的72个u32 bits，word10为统计flags、word11为零、word52起是五槽源mip域；不是未来GPU owner。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MaterialGraphLayout {
    /// SceneTable域真实named bank：(allocation id,实际容量,本帧新写)；None不伪造资源。
    pub named_parameters: Option<(u64, u64, bool)>,
    /// 原journal中尚会实际重放的旧bank写；同SceneTable域真实分配。
    pub named_parameter_replay: Arc<[(u64, u64)]>,
    /// 与逻辑纹理目录同长；空列仅供旧纯描述入口，生产列指向同版canonical物理根。
    pub texture_root_slots: Arc<[u32]>,
    /// 同一纹理预算域的真实lease id；尚未创建的新根为None，不伪造GPU身份。
    pub texture_allocation_ids: Arc<[Option<u64>]>,
    /// 本帧真正完整Copy的新根；读别名与此根使用同一个ResourceId。
    pub texture_upload_roots: Arc<[u32]>,
    pub normal_statistics: Arc<[super::MaterialGraphNormalMoment]>,
    pub normal_statistics_bank: bool,
    pub textures: Arc<[MaterialGraphTexture]>,
    pub sampling: Arc<[[u32; 72]]>,
    /// 仅实际活跃涂层的128B目录：六尺度字、uint flags/zero及三组32B独立UV。
    pub coating_sampling: Arc<[[u32; 44]]>,
    /// 两图实际96B：四tail尺度、两组坐标、两presence/两个零对齐字。
    pub specular_sampling: Arc<[[u32; 32]]>,
    /// 只含cast_shadow且AlphaMask的baseColor来源；None是白，找不到key是checker。
    pub mask_sources: Arc<[Option<String>]>,
    /// 原SceneTable账本已预付/当前128B三槽分配；旧目录仍空。
    pub surface_sampling: Arc<[MaterialGraphSurfaceSampling]>,
    /// 已有TextureCache或成功TextureUpdatePlan保证实际四分配bank存在。
    /// 旧无设备描述入口保持false，不能凭空推断其实际持久资源。
    pub fallback_bank: bool,
}

#[cfg(feature = "wgpu-backend")]
impl MaterialGraphLayout {
    pub(crate) fn with_named_parameter_replay(
        self: Arc<Self>,
        replay: Vec<(u64, u64)>,
    ) -> Arc<Self> {
        if self.named_parameter_replay.as_ref() == replay.as_slice() {
            return self;
        }
        let mut next = (*self).clone();
        next.named_parameter_replay = Arc::from(replay);
        Arc::new(next)
    }
}
