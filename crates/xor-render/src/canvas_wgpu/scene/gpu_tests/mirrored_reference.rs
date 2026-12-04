//! 明确CPU烘焙参考与独立阴影附件，避免所有对照都复用实例Shader变换。
use super::*;
use crate::production::RenderAssetSnapshot;

pub(super) fn baked(scale: [f32; 3], back: bool) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = super::tangent_probe::fixture(scale, back, true, -1.0);
    let parity = if scale.into_iter().filter(|v| *v < 0.0).count() % 2 == 1 {
        -1.0
    } else {
        1.0
    };
    let mesh = &mut assets.meshes[0];
    mesh.vertices = mesh
        .vertices
        .iter()
        .map(|vertex| {
            let mut value = *vertex;
            value.position = std::array::from_fn(|i| vertex.position[i] * scale[i]);
            value.normal = super::tangent_probe::unit(std::array::from_fn(|i| {
                f64::from(vertex.normal[i]) / f64::from(scale[i])
            }))
            .map(|v| v as f32);
            let tangent = super::tangent_probe::unit(std::array::from_fn(|i| {
                f64::from(vertex.tangent[i]) * f64::from(scale[i])
            }));
            value.tangent = [
                tangent[0] as f32,
                tangent[1] as f32,
                tangent[2] as f32,
                vertex.tangent[3] * parity,
            ];
            value
        })
        .collect::<Vec<_>>()
        .into();
    if parity < 0.0 {
        let mut indices = mesh.indices.to_vec();
        for triangle in indices.as_chunks_mut::<3>().0 {
            triangle.swap(1, 2);
        }
        mesh.indices = indices.into();
    }
    scene.objects[0].scale = [1.0; 3];
    (scene, assets)
}

pub(super) fn shadow(
    renderer: &WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("independent shadow depth readback"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut pool = crate::canvas_wgpu::uploads::FrameUploadPool::new(device, 65536, 8);
    let mut uploads = pool.begin(device).unwrap();
    let work =
        super::shadow_probe_support::draw(&renderer.scene, &mut encoder, &mut uploads, &view);
    assert_eq!(work.indexed_draw_calls, 1);
    uploads.finish(&mut encoder);
    queue.submit([encoder.finish()]);
    super::image::pixels(&texture, device, queue)
}

pub(super) fn same(a: &[u8], b: &[u8]) {
    assert_eq!(a, b, "同输入直接/可见列表图像必须一致");
}

pub(super) fn image(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    super::image::pixels(&render_frame(renderer, device, queue), device, queue)
}
