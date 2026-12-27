//! 紧密的外部三角网格和全部 Mip 由验收工具提供。场景身份及许可不进入渲染库。
use wgpu::{util::DeviceExt, *};
pub(super) const EXTENT: Extent3d = Extent3d {
    width: 2560,
    height: 1440,
    depth_or_array_layers: 1,
};
pub(super) const HDR: TextureFormat = TextureFormat::Rgba32Float;
pub(super) const RESULT: TextureFormat = TextureFormat::Rgba8Unorm;
pub(super) const IDS: TextureFormat = TextureFormat::Rg32Uint;

pub(super) struct Resources {
    pub(super) indices: Buffer,
    pub(super) count: u32,
    vertices: Buffer,
    tex: TextureView,
    sampler: Sampler,
    pub(super) ids: TextureView,
    pub(super) depth: TextureView,
    pub(super) four: [TextureView; 4],
    pub(super) output: TextureView,
}
impl Resources {
    pub(super) fn new(device: &Device, queue: &Queue) -> Self {
        let data =
            std::fs::read(std::env::var_os("XOR_VISIBILITY_MESH").expect("需要外部网格")).unwrap();
        assert_eq!(&data[..4], b"VBT1");
        let [n, count, width, height, mips] =
            bytemuck::pod_read_unaligned::<[u32; 5]>(&data[4..24]);
        let (v, rest) = data[24..].split_at(n as usize * 48);
        let (i, levels) = rest.split_at(count as usize * 4);
        assert!(count > 0 && count.is_multiple_of(3));
        assert!(i
            .as_chunks::<4>()
            .0
            .iter()
            .all(|&b| u32::from_le_bytes(b) < n));
        let buffer = |contents, other| {
            device.create_buffer_init(&util::BufferInitDescriptor {
                label: None,
                contents,
                usage: BufferUsages::STORAGE | other,
            })
        };
        let desc = |format| TextureDescriptor {
            label: None,
            size: EXTENT,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::TEXTURE_BINDING
                | TextureUsages::RENDER_ATTACHMENT
                | TextureUsages::COPY_SRC,
            view_formats: &[],
        };
        let view = |format| {
            device
                .create_texture(&desc(format))
                .create_view(&Default::default())
        };
        let tex = device
            .create_texture_with_data(
                queue,
                &TextureDescriptor {
                    size: Extent3d {
                        width,
                        height,
                        ..EXTENT
                    },
                    mip_level_count: mips,
                    usage: TextureUsages::TEXTURE_BINDING,
                    ..desc(TextureFormat::Rgba8UnormSrgb)
                },
                util::TextureDataOrder::LayerMajor,
                levels,
            )
            .create_view(&Default::default());
        Self {
            vertices: buffer(v, BufferUsages::empty()),
            indices: buffer(i, BufferUsages::INDEX),
            count,
            tex,
            sampler: device.create_sampler(&SamplerDescriptor {
                address_mode_u: AddressMode::Repeat,
                address_mode_v: AddressMode::Repeat,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                mipmap_filter: MipmapFilterMode::Linear,
                ..Default::default()
            }),
            depth: view(TextureFormat::Depth32Float),
            ids: view(IDS),
            output: view(RESULT),
            four: std::array::from_fn(|_| view(HDR)),
        }
    }

    pub(super) fn bind(&self, d: &Device, p: &RenderPipeline, bindings: &[u32]) -> BindGroup {
        let entries: Vec<_> = bindings
            .iter()
            .map(|&binding| BindGroupEntry {
                binding,
                resource: match binding {
                    0 => self.vertices.as_entire_binding(),
                    1 => self.indices.as_entire_binding(),
                    2 => BindingResource::TextureView(&self.tex),
                    3 => BindingResource::Sampler(&self.sampler),
                    4 => BindingResource::TextureView(&self.ids),
                    i => BindingResource::TextureView(&self.four[i as usize - 5]),
                },
            })
            .collect();
        d.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &p.get_bind_group_layout(0),
            entries: &entries,
        })
    }

    pub(super) fn read(&self, device: &Device, queue: &Queue) -> Vec<u32> {
        let size = u64::from(EXTENT.width * EXTENT.height) * 4;
        let buffer = device.create_buffer(&BufferDescriptor {
            label: None,
            size,
            usage: BufferUsages::COPY_DST | BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.output.texture().as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(EXTENT.width * 4),
                    rows_per_image: None,
                },
            },
            EXTENT,
        );
        queue.submit([encoder.finish()]);
        super::super::read_buffer(device, queue, &buffer, 0, size)
    }
}
