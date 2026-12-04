//! 作者字节与编译发射字节分别记账，不把它们冒称完整Factory shader字节。
use super::*;
pub(super) struct Program {
    pub value: Arc<xor_asset::CompiledMaterialProgram>,
    pub language: &'static str,
    pub author_bytes: usize,
    pub emitted_bytes: Option<usize>,
}
pub(super) fn color(index: usize) -> [f32; 3] {
    if index == 0 {
        return [1.0, 0.0, 0.0];
    }
    let extra = if index.is_multiple_of(4) { 0.125 } else { 0.0 };
    [
        0.125 + index as f32 / 128.0 + extra,
        0.25 + ((index * 3) % 64) as f32 / 128.0,
        0.5 + (index % 8) as f32 / 32.0,
    ]
}
pub(super) fn roughness(index: usize) -> f32 {
    0.25 + (index % 4) as f32 * 0.125
}
pub(super) fn compile(index: usize, expanded: bool) -> Program {
    let mut color = color(index);
    let sparse = index > 0 && index.is_multiple_of(4);
    if sparse {
        color[0] -= 0.125;
    }
    let roughness = roughness(index);
    let language = if index.is_multiple_of(3) {
        "graph"
    } else if index % 3 == 1 || sparse {
        "python"
    } else {
        "native"
    };
    if language == "graph" && !sparse {
        let mut graph = (*super::super::super::fixture::graph(roughness, color)).clone();
        if index == 0 {
            graph.nodes.extend([
                Node {
                    id: 300,
                    operation: Op::Constant {
                        value: Value::Vec2([0.9, 1.0]),
                    },
                },
                Node {
                    id: 301,
                    operation: Op::Constant {
                        value: Value::Vec2([-10.0, -5.0]),
                    },
                },
                Node {
                    id: 302,
                    operation: Op::Constant {
                        value: Value::Scalar(40.0),
                    },
                },
            ]);
            graph.nodes[1].operation = Op::TerrainWeights {
                slope: 300,
                height: 301,
                macro_scale: 302,
            };
        }
        if expanded && index == 6 {
            graph.outputs.roughness = None;
        }
        let artifact = xor_asset::MaterialProgramArtifact::Graph {
            graph: Arc::new(graph),
        };
        let author_bytes = serde_json::to_vec(&artifact).unwrap().len();
        return Program {
            value: xor_asset::compile_material_program(&artifact, "capacity.xmt").unwrap(),
            language: "graph",
            author_bytes,
            emitted_bytes: None,
        };
    }
    let source = if language == "python" || sparse {
        let red = if sparse {
            format!(
                "{} + texture_lod(\"clearcoat_factor\",vec2(0.0),0.0).a * 0.125",
                color[0]
            )
        } else {
            format!("{:?}", color[0])
        };
        format!("def material():\n    return surface(emissive=vec3({red},{:?},{:?}),roughness={roughness:?})\n", color[1],color[2])
    } else {
        format!("fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{{var s=XorSurface();s.emissive=vec3<f32>({:?},{:?},{:?});s.roughness={roughness:?};s.connected=12u;return s;}}",color[0],color[1],color[2])
    };
    let value = if language == "python" || sparse {
        support::compiled(&source)
    } else {
        xor_asset::compile_material_program(
            &xor_asset::MaterialProgramArtifact::Wgsl {
                abi: xor_xsl::native_wgsl::ABI_VERSION.into(),
                source: source.clone().into(),
                interface: Default::default(),
            },
            "capacity.wgsl",
        )
        .unwrap()
    };
    Program {
        emitted_bytes: value
            .as_wgsl()
            .and_then(|v| v.emission().ok().map(|e| e.source.len())),
        value,
        language: if sparse { "python" } else { language },
        author_bytes: source.len(),
    }
}
