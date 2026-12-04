//! 本帧整数ID的真实GPU复制票据；异步返回时仍用复制当时的源对象目录。
use super::{CanvasSurfaceOutputMetadata, WgpuCanvasSurfaceOutput};
use std::sync::Arc;

/// GPU返回的最近不透明对象；像素坐标为宿主atlas绝对坐标。
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasObjectIdHit {
    pub metadata: CanvasSurfaceOutputMetadata,
    pub pixel: [u32; 2],
    pub object_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanvasObjectIdQueryError {
    OutputNotRequested,
    PixelOutsideView,
    MappingFailed(String),
    InvalidToken(u32),
}

impl std::fmt::Display for CanvasObjectIdQueryError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OutputNotRequested => formatter.write_str("本视图没有请求对象ID输出"),
            Self::PixelOutsideView => formatter.write_str("对象ID查询像素不在本视图有效区域"),
            Self::MappingFailed(reason) => write!(formatter, "对象ID回读映射失败：{reason}"),
            Self::InvalidToken(token) => write!(formatter, "对象ID回读{token}不属于复制时源目录"),
        }
    }
}
impl std::error::Error for CanvasObjectIdQueryError {}

/// 仅含4B真实GPU复制目的与同版CPU源目录，不长期保留可被重用的输出附件。
/// 先提交consumer所在encoder，再调用read_async并由宿主正常轮询Device。
pub struct CanvasObjectIdQuery {
    buffer: wgpu::Buffer,
    metadata: CanvasSurfaceOutputMetadata,
    pixel: [u32; 2],
    source_objects: Arc<[String]>,
}

impl WgpuCanvasSurfaceOutput<'_> {
    /// 在当前宿主encoder复制实际R32Uint像素；不做CPU光线模拟或同步等待GPU。
    pub fn encode_object_id_query(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        pixel: [u32; 2],
    ) -> Result<CanvasObjectIdQuery, CanvasObjectIdQueryError> {
        let (texture, _) = self
            .object_id
            .ok_or(CanvasObjectIdQueryError::OutputNotRequested)?;
        let source_objects = self
            .source_objects
            .ok_or(CanvasObjectIdQueryError::OutputNotRequested)?;
        let rect = self.metadata.rect;
        if pixel[0] < rect.x
            || pixel[1] < rect.y
            || u64::from(pixel[0]) >= u64::from(rect.x) + u64::from(rect.width)
            || u64::from(pixel[1]) >= u64::from(rect.y) + u64::from(rect.height)
        {
            return Err(CanvasObjectIdQueryError::PixelOutsideView);
        }
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor same-frame object ID query"),
            size: 4,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: pixel[0],
                    y: pixel[1],
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: None,
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        Ok(CanvasObjectIdQuery {
            buffer,
            metadata: self.metadata.clone(),
            pixel,
            source_objects: source_objects.clone(),
        })
    }
}

impl CanvasObjectIdQuery {
    /// 注册异步回调。宿主正常提交/轮询；此方法不等待或隐式创建第二条GPU队列。
    pub fn read_async(
        self,
        callback: impl FnOnce(Result<CanvasObjectIdHit, CanvasObjectIdQueryError>)
            + wgpu::WasmNotSend
            + 'static,
    ) {
        let buffer = self.buffer.clone();
        self.buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                if let Err(error) = result {
                    callback(Err(CanvasObjectIdQueryError::MappingFailed(
                        error.to_string(),
                    )));
                    return;
                }
                let mapped = buffer.slice(..).get_mapped_range();
                let token = u32::from_le_bytes(mapped[..4].try_into().expect("固定4B映射"));
                drop(mapped);
                buffer.unmap();
                let object_id = if token == 0 {
                    Ok(None)
                } else {
                    self.source_objects
                        .get(token as usize)
                        .cloned()
                        .map(Some)
                        .ok_or(CanvasObjectIdQueryError::InvalidToken(token))
                };
                callback(object_id.map(|object_id| CanvasObjectIdHit {
                    metadata: self.metadata,
                    pixel: self.pixel,
                    object_id,
                }));
            });
    }
}
