//! 常量端口由三种真实前端编译；原字段目录定义ABI，不在测试伪造类型桩。
use super::*;
use cases::{Case, Values};
fn scalar(value: f32) -> String {
    if value == f32::MAX {
        "3.4028234663852886e38".into()
    } else {
        format!("{value:?}")
    }
}
pub(super) fn compiled(case: Case) -> Arc<xor_asset::CompiledMaterialProgram> {
    if case.raw_read {
        return raw_program(case.language);
    }
    let Values { factor, color, ior } = case.values;
    let names = ["specular_factor", "specular_color", "ior"];
    let values = [
        scalar(factor),
        format!(
            "vec3({},{},{})",
            scalar(color[0]),
            scalar(color[1]),
            scalar(color[2])
        ),
        scalar(ior),
    ];
    if case.language == 0 {
        let mut output = Output::default();
        let mut nodes = Vec::new();
        for (bit, value) in [
            Value::Scalar(factor),
            Value::Vec3(color),
            Value::Scalar(ior),
        ]
        .into_iter()
        .enumerate()
        {
            if case.mask & (1 << bit) != 0 {
                let id = bit as u32 + 1;
                nodes.push(Node {
                    id,
                    operation: Op::Constant { value },
                });
                match bit {
                    0 => output.specular_factor = Some(id),
                    1 => output.specular_color = Some(id),
                    _ => output.ior = Some(id),
                }
            }
        }
        return xor_asset::compile_material_program(
            &xor_asset::MaterialProgramArtifact::Graph {
                graph: Arc::new(MaterialGraph::new(nodes, output)),
            },
            "optics.xmt",
        )
        .unwrap();
    }
    if case.language == 1 {
        let fields = (0..3)
            .filter(|bit| case.mask & (1 << bit) != 0)
            .map(|bit| format!("{}={}", names[bit], values[bit]))
            .collect::<Vec<_>>()
            .join(",");
        return support::compiled(&format!("def material():\n    return surface({fields})\n"));
    }
    let mut source="fn material(input:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{var s=XorSurface();".to_owned();
    for (bit, (name, value)) in names.iter().zip(&values).enumerate() {
        if case.mask & (1 << bit) != 0 {
            source.push_str(&format!(
                "s.{name}={};",
                value.replace("vec3(", "vec3<f32>(")
            ));
        }
    }
    source.push_str(&format!(
        "s.connected={}u;return s;}}",
        u32::from(case.mask) << 6
    ));
    xor_asset::compile_material_program(
        &xor_asset::MaterialProgramArtifact::Wgsl {
            abi: xor_xsl::native_wgsl::ABI_VERSION.into(),
            source: source.into(),
            interface: Default::default(),
        },
        "optics.wgsl",
    )
    .unwrap()
}

/// 同一raw三字段经各前端读取并写回，双纹理保留，验证raw/effective不混用。
fn raw_program(language: usize) -> Arc<xor_asset::CompiledMaterialProgram> {
    use xor_asset::MaterialGraphParameter as P;
    if language == 0 {
        let graph = MaterialGraph::new(
            [P::SpecularFactor, P::SpecularColor, P::Ior]
                .into_iter()
                .enumerate()
                .map(|(i, parameter)| Node {
                    id: i as u32 + 1,
                    operation: Op::Parameter { parameter },
                })
                .collect(),
            Output {
                specular_factor: Some(1),
                specular_color: Some(2),
                ior: Some(3),
                ..Default::default()
            },
        );
        return xor_asset::compile_material_program(
            &xor_asset::MaterialProgramArtifact::Graph {
                graph: Arc::new(graph),
            },
            "raw-optics.xmt",
        )
        .unwrap();
    }
    if language == 1 {
        return support::compiled("def material():\n    return surface(specular_factor=param(\"specular_factor\"),specular_color=param(\"specular_color\"),ior=param(\"ior\"))\n");
    }
    let source="fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{var s=XorSurface();s.specular_factor=p.specular_factor;s.specular_color=p.specular_color;s.ior=p.ior;s.connected=448u;return s;}";
    xor_asset::compile_material_program(
        &xor_asset::MaterialProgramArtifact::Wgsl {
            abi: xor_xsl::native_wgsl::ABI_VERSION.into(),
            source: source.into(),
            interface: Default::default(),
        },
        "raw-optics.wgsl",
    )
    .unwrap()
}
