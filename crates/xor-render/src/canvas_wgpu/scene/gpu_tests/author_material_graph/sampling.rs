use super::*;
use xor_asset::{
    MaterialGraphTextureSlot as Slot, TextureMagFilter, TextureMinFilter, TextureSamplerDescriptor,
    TextureUvTransform,
};

pub(super) fn run(context: &Arc<xor_gpu::GpuContext>, attributes: bool) {
    let (mut actual, mut reference, mut assets) = fixture::sources(0.25, [1., 0., 0.]);
    actual.objects.truncate(1);
    reference.objects.truncate(1);
    for scene in [&mut actual, &mut reference] {
        let m = &mut scene.objects[0].material;
        m.inline_surface.alpha_mode = crate::production::RenderAlphaMode::Opaque;
        m.inline_surface.base_color = [0., 0., 0., 1.];
        m.inline_textures.base_color = Some("palette".into());
        m.inline_textures.coordinates.base_color = Some(TextureUvTransform {
            offset: [0.5, 0.],
            ..Default::default()
        });
        m.inline_textures.samplers.base_color = Some(TextureSamplerDescriptor {
            mag_filter: TextureMagFilter::Nearest,
            min_filter: TextureMinFilter::Nearest,
            ..Default::default()
        });
    }
    assets.textures.push(crate::production::RenderTextureAsset {
        key: "palette".into(),
        revision: 1,
        srgb: true,
        cooked_bc7: None,
        mip_provenance: None,
        mips: vec![crate::production::RenderTextureMip {
            width: 2,
            height: 1,
            rgba8: vec![255, 0, 0, 255, 0, 255, 0, 255].into(),
        }],
    });
    // 独立作者规则：rawUV(.75,.5)+原slot offset(.5,0)=1.25，Repeat/Nearest命中红色。
    let graph = MaterialGraph::new(
        vec![
            Node {
                id: 1,
                operation: Op::Constant {
                    value: Value::Vec2([0.75, 0.5]),
                },
            },
            Node {
                id: 2,
                operation: Op::Sample {
                    slot: Slot::BaseColor,
                    uv: Some(1),
                },
            },
            Node {
                id: 3,
                operation: Op::Swizzle {
                    input: 2,
                    components: vec![0, 1, 2],
                },
            },
            Node {
                id: 4,
                operation: Op::Constant {
                    value: Value::Scalar(0.25),
                },
            },
        ],
        Output {
            emissive: Some(3),
            roughness: Some(4),
            ..Default::default()
        },
    );
    actual.objects[0].material.inline_graph = Some(MaterialGraphOverride::Graph(Arc::new(graph)));
    let mut renderer = fixture::renderer(context, 0, SceneMsaaMode::Disabled, 64, &actual, &assets);
    let label = format!("e90-sample-slot-affine-attributes{attributes}");
    let observed = fixture::draw(&mut renderer, context, &actual, &format!("{label}-graph"));
    let expected = fixture::reference(
        context,
        &reference,
        &assets,
        SceneMsaaMode::Disabled,
        &format!("{label}-builtin"),
    );
    capture::equal_surface(&observed, &expected);

    // 运行算术overflow仅该连接回原effective值，不能连带吞掉合法roughness。
    let graph = MaterialGraph::new(
        vec![
            Node {
                id: 1,
                operation: Op::Constant {
                    value: Value::Vec3([f32::MAX; 3]),
                },
            },
            Node {
                id: 2,
                operation: Op::Multiply { a: 1, b: 1 },
            },
            Node {
                id: 3,
                operation: Op::Constant {
                    value: Value::Scalar(0.25),
                },
            },
        ],
        Output {
            emissive: Some(2),
            roughness: Some(3),
            ..Default::default()
        },
    );
    actual.objects[0].material.inline_surface.emissive_color = [1., 0., 0.];
    actual.objects[0].material.inline_surface.emissive_strength = 1.;
    actual.objects[0].material.inline_graph = Some(MaterialGraphOverride::Graph(Arc::new(graph)));
    renderer.set_scene(&actual);
    let observed = fixture::draw(
        &mut renderer,
        context,
        &actual,
        &format!("e90-overflow-fallback-attributes{attributes}"),
    );
    capture::equal_surface(&observed, &expected);
}
