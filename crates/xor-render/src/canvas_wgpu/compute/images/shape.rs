use super::super::{types::*, ComputeError as E};
#[derive(Default)]
pub(in crate::canvas_wgpu::compute) struct ImageShapes {
    pub textures: Vec<TextureShape>,
    pub samplers: Vec<usize>,
    pub bytes: u64,
}
pub(in crate::canvas_wgpu::compute) struct TextureShape {
    pub slot: u32,
    pub input: usize,
    pub dimension: ComputeTextureDimension,
    pub format: ComputeTextureFormat,
    pub extent: [u32; 3],
    pub mips: Vec<MipShape>,
    pub bytes: u64,
    pub features: wgpu::TextureFormatFeatures,
}
pub(in crate::canvas_wgpu::compute) struct MipShape {
    pub extent: [u32; 3],
    pub row: u32,
    pub pitch: u32,
    pub upload_bytes: u64,
}
impl ImageShapes {
    pub(in crate::canvas_wgpu::compute) fn new<'a>(
        r: impl Into<ShaderResourceInputs<'a>>,
        context: &xor_gpu::GpuContext,
    ) -> Result<Self, E> {
        let r: ShaderResourceInputs<'a> = r.into();
        Self::describe(
            r,
            &context.device().limits(),
            |f| context.format_features(f),
            context
                .downlevel_capabilities()
                .flags
                .contains(wgpu::DownlevelFlags::ANISOTROPIC_FILTERING),
        )
    }
    /// 共用纯形状核；生产只喂原Context已授权格式能力，单测不冒实际设备验收。
    pub(in crate::canvas_wgpu::compute) fn describe<'a>(
        r: impl Into<ShaderResourceInputs<'a>>,
        l: &wgpu::Limits,
        format_features: impl Fn(wgpu::TextureFormat) -> wgpu::TextureFormatFeatures,
        anisotropic: bool,
    ) -> Result<Self, E> {
        let r: ShaderResourceInputs<'a> = r.into();
        if r.textures.len() + r.buffers.len() > 64 {
            return Err(E::Invalid("Texture与Buffer项数合计超过64".into()));
        }
        if r.samplers.len() > 64 {
            return Err(E::Invalid("Sampler项数超过64".into()));
        }
        let mut out = Self::default();
        out.textures
            .try_reserve_exact(r.textures.len())
            .map_err(|_| E::Invalid("图像形状分配失败".into()))?;
        for (input, t) in r.textures.iter().enumerate() {
            let [w, h, d] = t.extent;
            let max = match t.dimension {
                ComputeTextureDimension::D2 => l.max_texture_dimension_2d,
                ComputeTextureDimension::D3 => l.max_texture_dimension_3d,
            };
            if w == 0
                || h == 0
                || d == 0
                || w > max
                || h > max
                || match t.dimension {
                    ComputeTextureDimension::D2 => d > l.max_texture_array_layers,
                    ComputeTextureDimension::D3 => d > max,
                }
            {
                return Err(E::Invalid("真实Texture维数/extent超设备上限".into()));
            }
            let longest = if t.dimension == ComputeTextureDimension::D3 {
                w.max(h).max(d)
            } else {
                w.max(h)
            };
            if t.mips.is_empty() || t.mips.len() > (32 - longest.leading_zeros()) as usize {
                return Err(E::Invalid("Texture mip数量无效".into()));
            }
            let features = format_features(t.format.gpu());
            let required = wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST;
            if !features.allowed_usages.contains(required) {
                return Err(E::Unsupported("实际Device格式不支持纹理Copy".into()));
            }
            let mut mips = Vec::new();
            let mut bytes = 0u64;
            for (level, data) in t.mips.iter().enumerate() {
                let extent = [
                    (w >> level).max(1),
                    (h >> level).max(1),
                    if t.dimension == ComputeTextureDimension::D3 {
                        (d >> level).max(1)
                    } else {
                        d
                    },
                ];
                let row = extent[0]
                    .checked_mul(t.format.texel_bytes())
                    .ok_or_else(|| E::Invalid("纹理行宽溢出".into()))?;
                let pitch = row
                    .checked_add(255)
                    .map(|v| v / 256 * 256)
                    .ok_or_else(|| E::Invalid("纹理pitch溢出".into()))?;
                let rows = u64::from(extent[1]) * u64::from(extent[2]);
                let logical = u64::from(row)
                    .checked_mul(rows)
                    .ok_or_else(|| E::Invalid("纹理体积字节溢出".into()))?;
                let upload_bytes = u64::from(pitch)
                    .checked_mul(rows)
                    .ok_or_else(|| E::Invalid("纹理slab体积溢出".into()))?;
                if (!data.is_empty() && data.len() as u64 != logical)
                    || upload_bytes > l.max_buffer_size
                {
                    return Err(E::Invalid("纹理mip texel字节/padded slab容量不同".into()));
                }
                bytes = bytes
                    .checked_add(logical)
                    .ok_or_else(|| E::Invalid("纹理字节溢出".into()))?;
                mips.push(MipShape {
                    extent,
                    row,
                    pitch,
                    upload_bytes,
                });
            }
            out.bytes = out
                .bytes
                .checked_add(bytes)
                .ok_or_else(|| E::Invalid("纹理总量溢出".into()))?;
            if out.bytes > MAX_BUFFER_BYTES {
                return Err(E::Invalid("纹理资源总量超过16MiB Host政策".into()));
            }
            out.textures.push(TextureShape {
                slot: t.slot,
                input,
                dimension: t.dimension,
                format: t.format,
                extent: t.extent,
                mips,
                bytes,
                features,
            });
        }
        out.textures.sort_unstable_by_key(|t| t.slot);
        if out.textures.windows(2).any(|t| t[0].slot == t[1].slot) {
            return Err(E::Invalid("重复Texture slot".into()));
        }
        out.samplers = (0..r.samplers.len()).collect();
        out.samplers.sort_unstable_by_key(|i| r.samplers[*i].slot);
        if out
            .samplers
            .windows(2)
            .any(|p| r.samplers[p[0]].slot == r.samplers[p[1]].slot)
        {
            return Err(E::Invalid("重复Sampler slot".into()));
        }
        for s in r.samplers {
            super::sampler::validate(s)?;
            if s.anisotropy > 1 && !anisotropic {
                return Err(E::Unsupported(
                    "实际Device不支持anisotropic filtering".into(),
                ));
            }
        }
        Ok(out)
    }
    pub(in crate::canvas_wgpu::compute) fn texture(
        &self,
        slot: u32,
    ) -> Result<(usize, &TextureShape), E> {
        let i = self
            .textures
            .binary_search_by_key(&slot, |t| t.slot)
            .map_err(|_| E::Invalid("未知Texture slot".into()))?;
        Ok((i, &self.textures[i]))
    }
}
