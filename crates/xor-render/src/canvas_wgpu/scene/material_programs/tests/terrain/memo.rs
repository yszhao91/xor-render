//! 将真实高度组接到两个宿主入口并通过 WGSL 校验。弱设备必须保留完整图求值。
use super::*;
use crate::canvas_wgpu::scene::{pipeline, surface_memo, surface_outputs};
pub(super) fn validate_pair(recipe: &xor_asset::TerrainMaterialRecipe) {
    let p = xor_asset::CompiledMaterialProgram::from_graph(
        xor_asset::shared_material_graph_program(Arc::new(recipe.graph().unwrap())).unwrap(),
    );
    let quality = crate::production::SpecularAaMode::GeometricAndTexture;
    let limits = wgpu::Limits {
        max_color_attachments: 7,
        max_color_attachment_bytes_per_sample: 72,
        max_sampled_textures_per_shader_stage: 32,
        ..Default::default()
    };
    assert!(surface_memo::eligible(&p));
    assert!(surface_memo::capable(&limits));
    let main =
        pipeline::test_author_family_source(true, true, true, quality, 0, false, true, false);
    let main = generate_one(&p, ProgramConsumer::Main, 7)
        .unwrap()
        .apply(main, ProgramConsumer::Main, true)
        .unwrap();
    assert_eq!(
        surface_memo::link_receiver(main.host().to_owned(), &wgpu::Limits::default()),
        main.host()
    );
    let cached = surface_memo::link_receiver(main.host().to_owned(), &limits);
    assert!(cached.contains("textureLoad(memo_tag"));
    assert!(cached.contains("tag.y==input.position.z"));
    super::super::shaders::validate(&cached);
    let producer = surface_outputs::test_author_surface_source(
        true,
        true,
        true,
        crate::canvas::CanvasAuxiliaryOutputs {
            depth: true,
            normal_roughness: true,
            motion_vectors: true,
            object_id: true,
        },
        true,
        quality,
    );
    let producer = surface_memo::producer(producer);
    let producer = generate_one(&p, ProgramConsumer::Main, 7)
        .unwrap()
        .apply(producer, ProgramConsumer::SurfaceRoughness, true)
        .unwrap();
    assert!(producer.host().contains("result.memo_key="));
    super::super::shaders::validate(producer.host());
}
