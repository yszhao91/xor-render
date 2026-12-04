//! 手写两套线性UV与平面框架；图片源/作者数据不从actualGPU目录复制。
use super::*;
pub(super) fn data() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = f::data();
    let vertices = assets.meshes[0]
        .vertices
        .iter()
        .copied()
        .enumerate()
        .map(|(i, mut v)| {
            v.normal = [0., 0., 1.];
            v.tangent = [1., 0., 0., 1.];
            v.uv = [[0.125, 0.125], [0.875, 0.125], [0.125, 0.875]][i];
            v
        })
        .collect::<Vec<_>>();
    assets.meshes[0].uv1 = Some(
        vertices
            .iter()
            .map(|v| [1. - v.uv[0], v.uv[1]])
            .collect::<Vec<_>>()
            .into(),
    );
    assets.meshes[0].vertices = vertices.into();
    assets.meshes[0].submeshes[0].uv1_available = true;
    scene.objects[0].material.inline_surface.roughness = 0.8;
    // 所有颜色来自非零实际主图；有真实纹理的槽才构成UV需求。
    let d = TextureSamplerDescriptor {
        mag_filter: TextureMagFilter::Nearest,
        min_filter: TextureMinFilter::Nearest,
        ..Default::default()
    };
    scene.objects[0].material.inline_textures.samplers =
        MaterialTextureSamplers::from_slots([Some(d); 5]);
    for texture in &mut assets.textures {
        texture.mips.truncate(1);
    }
    // normal为常量，坐标变化只检查物理框架，避免用滤波误差掩盖方向错误。
    assets.textures[1].mips[0].rgba8 = [180u8, 150, 240, 255].repeat(32 * 32).into();
    (scene, assets)
}
pub(super) fn only_slot(scene: &mut CanvasSceneSnapshot, slot: usize) {
    let names: [Option<String>; 5] =
        std::array::from_fn(|i| (i == slot).then(|| format!("slot{i}")));
    let samplers = scene.objects[0].material.inline_textures.samplers;
    scene.objects[0].material.inline_textures = RenderMaterialTextures {
        anisotropy: None,
        sheen: None,
        transmission: None,
        volume: None,
        specular: None,

        base_color: names[0].clone(),
        normal: names[1].clone(),
        metallic_roughness: names[2].clone(),
        occlusion: names[3].clone(),
        emissive: names[4].clone(),
        samplers,
        coordinates: Default::default(),
        clearcoat: None,
    };
    scene.objects[0].material.inline_surface.alpha_mode = if slot == 0 {
        RenderAlphaMode::Mask
    } else {
        RenderAlphaMode::Opaque
    };
}
pub(super) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) -> WgpuCanvasRenderer {
    super::super::data_layers::fixture::renderer(context, scene, assets, f::config())
}
/// 独立f64 T×R×S角点参考；不调用资产apply/生产SamplingKey。
pub(super) fn bake_uv(mesh: &mut RenderMeshAsset, uv: xor_asset::TextureUvTransform) {
    let (s, c) = f64::from(uv.rotation).sin_cos();
    let vertices = mesh
        .vertices
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let source = if uv.tex_coord == 1 {
                mesh.uv1.as_ref().unwrap()[i]
            } else {
                v.uv
            };
            let [u, w] = source.map(f64::from);
            let [sx, sy] = uv.scale.map(f64::from);
            let mut v = *v;
            v.uv = [
                (c * sx * u - s * sy * w + f64::from(uv.offset[0])) as f32,
                (s * sx * u + c * sy * w + f64::from(uv.offset[1])) as f32,
            ];
            v
        })
        .collect::<Vec<_>>();
    mesh.vertices = vertices.into();
}
