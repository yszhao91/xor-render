//! AOV资格沿真实输出/地表细法线判断，不因为作者全拆批而扩大资源准入。
use super::*;

#[test]
fn surface_eligibility_keeps_main_only_graph_passthrough_and_native_closure() {
    assert!(program_affects_surface(&constant(0.3)));
    let main_only = compiled(
        vec![Node {
            id: 1,
            operation: Op::Constant {
                value: Value::Vec3([0.4; 3]),
            },
        }],
        Output {
            emissive: Some(1),
            ..Default::default()
        },
    );
    assert!(!program_affects_surface(&main_only));
    let normal = compiled(
        vec![Node {
            id: 1,
            operation: Op::Constant {
                value: Value::Vec3([0., 1., 0.]),
            },
        }],
        Output {
            normal_world: Some(1),
            ..Default::default()
        },
    );
    assert!(program_affects_surface(&normal));
    let mut graph = terrain::recipe().graph().unwrap();
    graph.outputs.roughness = None;
    graph.outputs.normal_world = None;
    let terrain = xor_asset::CompiledMaterialProgram::from_graph(
        xor_asset::shared_material_graph_program(Arc::new(graph)).unwrap(),
    );
    assert!(
        program_affects_surface(&terrain),
        "地表细法线不要求显式normal输出"
    );
    let native = Arc::new(xor_asset::CompiledMaterialProgram::Wgsl(
        xor_xsl::native_wgsl::compile(
            "fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{return XorSurface();}",
            "empty.wgsl", &Default::default(),
        ).unwrap(),
    ));
    assert!(program_affects_surface(&native), "Native保完整material闭包");
}
