//! 原生附件回读适配；渲染主链与 Web 示例共享，只有文件输出属于宿主。
use std::{
    fs::OpenOptions,
    io::{Read, Write},
    path::Path,
    sync::mpsc,
    time::Duration,
};

pub(super) async fn run(
    path: &Path,
    studio: bool,
    model: Option<&Path>,
    board: Option<&str>,
) -> Result<(), String> {
    const WIDTH: u32 = 640;
    const HEIGHT: u32 = 360;
    let context = super::host::context(super::host::instance(), None).await?;
    let mut demo = super::host::Demo::new(
        context.clone(),
        wgpu::TextureFormat::Rgba8UnormSrgb,
        super::host::quality::config(true, false, true),
    )
    .await?;
    if studio {
        let camera = if let Some(board) = board {
            match board {
                "instances-64" => [35., 40., 18.],
                "instances-1024" => [35., 40., 65.],
                "material-matrix" => [0., 8., 13.],
                _ => [0., 8., 9.],
            }
        } else if model.is_some() {
            [35.0, 15.0, 3.8]
        } else {
            [30.0, 20.0, 8.0]
        };
        demo.configure(super::scene::SceneConfig::checked(
            &[
                camera[0], camera[1], camera[2], 0.25, 0.7, 0.65, 0.0, 1500.0, 45.0, 50.0,
            ],
            "shaded",
        )?)?;
        demo.load_environment(include_bytes!("../web_scene/assets/studio_small_09_1k.hdr"))?;
        if let Some(model) = model {
            let mut bytes = Vec::new();
            std::fs::File::open(model)
                .map_err(|e| e.to_string())?
                .take(super::host::model_payload::limits().max_output_bytes + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            println!("XOR_RENDER_MODEL:{}", demo.load_model(&bytes)?);
        } else if board.is_none() {
            demo.select_scene("lab")?;
            println!(
                "XOR_RENDER_XSL:{}",
                demo.apply_xsl(super::host::DEFAULT_XSL)?
            );
        }
    }
    if let Some(board) = board {
        demo.select_scene(board)?;
    }
    let device = context.device();
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Xor public demo output"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    for _ in 0..64 {
        demo.draw(&view, WIDTH, HEIGHT).await?;
        device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(30)),
            })
            .map_err(|error| error.to_string())?;
        if demo.studio_ready() {
            break;
        }
    }
    if !demo.studio_ready() {
        return Err("64次实际准备帧后HDR仍未Ready，拒绝输出未完成的演示".into());
    }
    println!("XOR_RENDER_DIAGNOSTICS:{}", demo.diagnostics_json()?);
    let bytes_per_row = WIDTH * 4; // 640 的 RGBA 行已满足 256 字节对齐。
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Xor public demo readback"),
        size: u64::from(bytes_per_row) * u64::from(HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut frame = context.create_frame_encoder(Some("Xor public demo readback"));
    frame.encoder_mut().copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row),
                rows_per_image: Some(HEIGHT),
            },
        },
        texture.size(),
    );
    context
        .submit_frame(frame.finish())
        .map_err(|error| error.to_string())?;
    let (send, receive) = mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let _ = send.send(result);
        });
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .map_err(|error| error.to_string())?;
    receive
        .recv_timeout(Duration::from_secs(30))
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?;
    let data = buffer.slice(..).get_mapped_range();
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    write!(file, "P6\n{WIDTH} {HEIGHT}\n255\n").map_err(|error| error.to_string())?;
    for rgba in data.as_chunks::<4>().0 {
        file.write_all(&rgba[..3])
            .map_err(|error| error.to_string())?;
    }
    drop(data);
    buffer.unmap();
    println!(
        "已输出 {}；实际设备 {:?}",
        path.display(),
        context.adapter().get_info()
    );
    Ok(())
}
