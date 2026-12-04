use super::*;
pub(super) fn bytes(v: &Value) -> Vec<u8> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|v| u8::try_from(v.as_u64().unwrap()).unwrap())
        .collect()
}
pub(super) fn resources(case: &Value) -> (Vec<ComputeBufferInput>, [ComputeTextureInput; 1]) {
    let r = &case["arguments"]["request"];
    let buffers = r["buffers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| ComputeBufferInput {
            slot: b["slot"].as_u64().unwrap() as u32,
            size: b["size"].as_u64().unwrap(),
            initial: bytes(&b["initial"]),
            kind: match b["kind"].as_str().unwrap() {
                "vertex" => ComputeBufferKind::Vertex,
                "index" => ComputeBufferKind::Index,
                _ => panic!("非fixture用途"),
            },
        })
        .collect();
    let e = &case["extent"];
    (
        buffers,
        [ComputeTextureInput {
            slot: 100,
            dimension: ComputeTextureDimension::D2,
            format: ComputeTextureFormat::Rgba16Float,
            extent: [
                e[0].as_u64().unwrap() as u32,
                e[1].as_u64().unwrap() as u32,
                1,
            ],
            mips: vec![vec![]],
        }],
    )
}
pub(super) fn program(depth: bool) -> GraphicsProgramRequest {
    GraphicsProgramRequest {
        vertex_entry: "vs".into(),
        fragment_entry: "fs".into(),
        overrides: vec![],
        color_format: ComputeTextureFormat::Rgba16Float,
        vertex_layouts: vec![GraphicsVertexLayout {
            array_stride: 32,
            attributes: vec![
                GraphicsVertexAttribute {
                    shader_location: 0,
                    format: GraphicsVertexFormat::Float32x3,
                    offset: 0,
                },
                GraphicsVertexAttribute {
                    shader_location: 1,
                    format: GraphicsVertexFormat::Float32x4,
                    offset: 16,
                },
            ],
        }],
        depth: depth.then_some(GraphicsDepthState {
            write_enabled: true,
            compare: GraphicsCompare::Less,
        }),
    }
}
pub(super) fn pass() -> GraphicsPassRequest {
    let bind = vec![GraphicsVertexBinding {
        slot: 0,
        buffer_slot: 10,
        offset: 16,
        size: 320,
    }];
    GraphicsPassRequest {
        bindings: vec![],
        target_slot: 100,
        scissor: None,
        clear: [0.125, 0.25, 0.5, 1.0],
        depth_clear: Some(1.0),
        draws: vec![
            GraphicsDraw {
                vertex_buffers: bind.clone(),
                kind: GraphicsDrawKind::Indexed {
                    buffer_slot: 20,
                    offset: 2,
                    size: 12,
                    format: GraphicsIndexFormat::Uint16,
                    first_index: 0,
                    index_count: 6,
                    base_vertex: 0,
                },
            },
            GraphicsDraw {
                vertex_buffers: bind.clone(),
                kind: GraphicsDrawKind::Vertices {
                    first_vertex: 4,
                    vertex_count: 3,
                },
            },
            GraphicsDraw {
                vertex_buffers: bind,
                kind: GraphicsDrawKind::Indexed {
                    buffer_slot: 30,
                    offset: 4,
                    size: 16,
                    format: GraphicsIndexFormat::Uint32,
                    first_index: 1,
                    index_count: 3,
                    base_vertex: -1,
                },
            },
        ],
    }
}
