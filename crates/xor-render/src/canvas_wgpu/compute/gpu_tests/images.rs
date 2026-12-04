//! 不创建裸Texture/PSO；所有输入、上传、执行、结果都经真实Host与Cook。
mod filtering;
use super::super::*;
use super::{fixture as f, requests};
pub(super) use filtering::sampling;
use serde_json::json;
fn view(d: ComputeTextureViewDimension) -> ComputeTextureView {
    ComputeTextureView {
        dimension: d,
        base_mip: 0,
        mip_count: 1,
        base_layer: 0,
        layer_count: 1,
    }
}
fn binding(binding: u32, slot: u32, d: ComputeTextureViewDimension) -> ComputeBinding {
    ComputeBinding {
        group: 0,
        binding,
        resource: ComputeBindingResource::Texture {
            texture_slot: slot,
            view: view(d),
        },
    }
}
fn run(
    context: &std::sync::Arc<xor_gpu::GpuContext>,
    renderer: &mut crate::canvas_wgpu::WgpuCanvasRenderer,
    p: &PreparedComputeProgram,
    r: &ComputeDispatchRequest,
) -> ComputeReadback {
    let plan = renderer.plan_compute(p, r).unwrap();
    assert!(plan.will_execute());
    let mut frame = context.create_frame_encoder(Some("Host actual image resource"));
    let ticket = renderer.encode_compute(&mut frame, plan).unwrap();
    context.submit_frame(frame.finish()).unwrap();
    f::read(context, ticket).unwrap()
}
pub(super) fn volume() {
    let context = f::context();
    let project = f::Project::new("volume");
    std::fs::write(project.root.join("Assets/Compute/reverse.wgsl"),"@group(0) @binding(0) var source_image:texture_3d<u32>; @group(0) @binding(1) var destination:texture_storage_3d<rgba32uint,write>; @compute @workgroup_size(1) fn main(@builtin(global_invocation_id) id:vec3u){if all(id<textureDimensions(destination)){textureStore(destination,vec3i(id),textureLoad(source_image,vec3i(id),0)+vec4u(3,5,7,11));}}").unwrap();
    let source = project.cook("wgsl");
    let mut renderer = f::renderer(&context, f::config());
    let before = f::charges(&renderer);
    let resident = renderer.scene.compute_texture_budget().used_bytes();
    let words = (0u32..48)
        .map(|n| u32::MAX.wrapping_sub(n * 17))
        .collect::<Vec<_>>();
    let bytes = words
        .iter()
        .flat_map(|n| n.to_le_bytes())
        .collect::<Vec<_>>();
    let r = ComputeDispatchRequest {
        textures: vec![
            ComputeTextureInput {
                slot: 0,
                dimension: ComputeTextureDimension::D3,
                format: ComputeTextureFormat::Rgba32Uint,
                extent: [3, 2, 2],
                mips: vec![bytes],
            },
            ComputeTextureInput {
                slot: 1,
                dimension: ComputeTextureDimension::D3,
                format: ComputeTextureFormat::Rgba32Uint,
                extent: [3, 2, 2],
                mips: vec![vec![]],
            },
        ],
        bindings: vec![
            binding(0, 0, ComputeTextureViewDimension::D3),
            binding(1, 1, ComputeTextureViewDimension::D3),
        ],
        workgroups: [3, 2, 2],
        texture_readback: vec![ComputeTextureReadRange {
            texture_slot: 1,
            mip: 0,
            origin: [0; 3],
            extent: [3, 2, 2],
        }],
        ..Default::default()
    };
    let p = renderer
        .prepare_compute_program(
            &source,
            &ComputeProgramRequest {
                entry: "main".into(),
                overrides: vec![],
            },
            &r,
        )
        .unwrap();
    let result = run(&context, &mut renderer, &p, &r);
    assert!(result.buffers().is_empty());
    assert_eq!(result.textures().len(), 1);
    let t = &result.textures()[0];
    assert_eq!(t.slot(), 1);
    assert_eq!(t.extent(), [3, 2, 2]);
    assert_eq!(t.format(), ComputeTextureFormat::Rgba32Uint);
    let actual = requests::decode(t.bytes());
    let expected = words
        .iter()
        .enumerate()
        .map(|(i, n)| n.wrapping_add([3, 5, 7, 11][i % 4]))
        .collect::<Vec<_>>();
    assert_eq!(actual, expected);
    assert_eq!(
        renderer.scene.compute_texture_budget().used_bytes(),
        resident,
        "CPU结果不pin真实Texture lease"
    );
    project.record("volume",&json!({"extent":[3,2,2],"format":"rgba32uint","actual":actual,"expected":expected,"sequence":result.submission_sequence(),"layout_signature":p.layout_signature(),"resident_before":resident,"resident_after":renderer.scene.compute_texture_budget().used_bytes()}));
    drop(result);
    assert_eq!(f::charges(&renderer), before);
}
