//! 世界单位沿原局部影夹具：2单位高光源、1×1平面；UV0中线对应几何x=0。
use super::*;
use crate::canvas_scene::CanvasWindParameters;
fn scene(left: Option<f32>, wind: bool, shift: bool) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut source, mut assets) = f::data();
    source.objects.truncate(1);
    if let Some(left) = left {
        let displacement = if shift { 0.25 } else { 0.0 };
        let vertices =
            [[left, -1., 1.], [1., -1., 1.], [1., 1., 1.], [left, 1., 1.]].map(|position| {
                RenderMeshVertex {
                    uv: [(position[0] + 1.) * 0.5, (position[1] + 1.) * 0.5],
                    position: [
                        position[0] * 0.5 + displacement,
                        position[1] * 0.5,
                        position[2],
                    ],
                    normal: [0., 0., 1.],
                    tangent: [1., 0., 0., 1.],
                }
            });
        assets.meshes.push(RenderMeshAsset {
            key: "author-local-mask-plane".into(),
            revision: 1,
            animation: None,
            uv1: None,
            vertices: vertices.to_vec().into(),
            indices: vec![0, 1, 2, 0, 2, 3].into(),
            submeshes: vec![RenderSubmesh {
                primitive: Default::default(),
                volume_transform: None,
                uv1_available: false,
                tangent_tex_coord: 0,
                edge_indices: None,
                index_start: 0,
                index_count: 6,
                material_slot: 0,
                default_material: None,
            }],
        });
        let mut caster = CanvasSceneObject::new("author-local-hidden", CanvasSceneShape::Plane);
        caster.mesh_asset = Some("author-local-mask-plane".into());
        caster.visible = false;
        caster.shadow_caster_policy = CanvasShadowCasterPolicy::CastWhenHidden;
        caster.material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
        caster.material.inline_surface.alpha_cutoff = 0.5;
        caster.material.inline_surface.double_sided = true;
        if wind {
            caster.wind = Some(CanvasWindParameters {
                enabled: true,
                direction: [1., 0.],
                amplitude: 0.25,
                root_height: -10.,
                bend_height: 1.,
                frequency_hz: 0.,
                phase_radians: std::f32::consts::FRAC_PI_2,
            });
        }
        source.objects.push(caster);
    }
    (source, assets)
}
pub(super) fn actual(mask: Option<&str>, wind: bool) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut source, mut assets) = scene(Some(-1.), wind, false);
    let body = mask.map_or_else(String::new, |expr| {
        format!("\ndef material_mask():\n    return {expr}\n")
    });
    let program = xor_xsl::compile_xsl(
        &format!("def material():\n    return surface()\n{body}"),
        "local-mask.xsl",
    )
    .unwrap();
    assets.materials.push(RenderMaterialAsset {
        key: "author-local-mask".into(),
        revision: 1,
        label: "Author Mask".into(),
        named_parameters: Default::default(),
        surface: source.objects[1].material.inline_surface.clone(),
        textures: Default::default(),
        program: Some(xor_asset::ReadyMaterialProgram::from_surface(program)),
    });
    source.objects[1].material.use_inline = false;
    source.objects[1].material.slots = vec!["author-local-mask".into()];
    (source, assets)
}
pub(super) fn reference(
    left: Option<f32>,
    wind: bool,
) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    scene(left, false, wind)
}
pub(super) fn depth(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) -> Vec<Vec<f32>> {
    let snapshot = renderer
        .scene
        .local_shadows
        .lighting_snapshot()
        .expect("两个实际局部光的深度数组");
    let depth = observation::depth(snapshot.test_texture(), context, label);
    assert_eq!(depth.len(), 7);
    assert!(depth
        .iter()
        .flatten()
        .all(|v| v.is_finite() && (0.0..=1.0).contains(v)));
    depth
}
