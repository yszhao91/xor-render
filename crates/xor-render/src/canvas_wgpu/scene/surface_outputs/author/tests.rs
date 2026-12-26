//! 真实冷selector决定AOV程序资格，不能靠GPU测试连接额外normal输出来掩盖缺口。
use super::*;
use xor_asset::{
    MaterialGraph, MaterialGraphNode as Node, MaterialGraphOperation as Op,
    MaterialGraphSurfaceOutput as Output, MaterialGraphValue as Value,
};

#[test]
fn specialized_surface_keys_follow_actual_resource_families_and_program_identity() {
    let program = xor_xsl::compile_xsl(
        "def material():\n    return surface(roughness=texture(\"transmission\",uv()).r)\n",
        "surface.xsl",
    )
    .unwrap();
    let ordinary = xor_xsl::compile_xsl(
        "def material():\n    return surface(roughness=0.5)\n",
        "ordinary.xsl",
    )
    .unwrap();
    use crate::canvas_wgpu::scene::material_programs::AuthorVariantKey;
    let mut demand = AuthorSceneDemand::test_programs([
        (
            AuthorVariantKey {
                family: 0,
                program: program.digest(),
                controlled: false,
                raster: 0,
                role: crate::canvas_wgpu::scene::material_programs::AuthorRasterRole::Direct,
            },
            program.clone(),
        ),
        (
            AuthorVariantKey {
                family: 0,
                program: ordinary.digest(),
                controlled: false,
                raster: 0,
                role: crate::canvas_wgpu::scene::material_programs::AuthorRasterRole::Direct,
            },
            ordinary.clone(),
        ),
        (
            AuthorVariantKey {
                family: 128,
                program: program.digest(),
                controlled: false,
                raster: 0,
                role: crate::canvas_wgpu::scene::material_programs::AuthorRasterRole::Direct,
            },
            program.clone(),
        ),
    ]);
    let keys = |d: &AuthorSceneDemand| {
        d.surface_programs()
            .flat_map(|(key, p, mask, _)| {
                (0u8..4)
                    .filter(move |slot| mask & (1 << slot) != 0)
                    .map(move |slot| {
                        (
                            p.digest(),
                            resource_family(key.family, p),
                            key.controlled,
                            slot,
                        )
                    })
            })
            .collect::<BTreeSet<_>>()
    };
    assert_eq!(
        keys(&demand),
        BTreeSet::from([
            (program.digest(), 4, false, 0),
            (program.digest(), 132, false, 0),
            (ordinary.digest(), 0, false, 0)
        ])
    );
    demand.families[128] = false;
    assert_eq!(keys(&demand).len(), 2, "实际资源族变化必须改变Surface需求");
}

fn terrain_graph() -> Arc<xor_asset::CompiledMaterialGraph> {
    xor_asset::shared_material_graph_program(Arc::new(MaterialGraph::new(
        vec![
            Node {
                id: 0,
                operation: Op::Constant {
                    value: Value::Vec2([0., 0.03]),
                },
            },
            Node {
                id: 1,
                operation: Op::Constant {
                    value: Value::Vec2([100., 200.]),
                },
            },
            Node {
                id: 2,
                operation: Op::Constant {
                    value: Value::Scalar(40.),
                },
            },
            Node {
                id: 3,
                operation: Op::TerrainWeights {
                    slope: 0,
                    height: 1,
                    macro_scale: 2,
                },
            },
        ],
        Output {
            base_color: Some(3),
            ..Default::default()
        },
    )))
    .unwrap()
}

#[test]
fn base_color_only_terrain_keeps_real_surface_selector_and_fine_normal_shader() {
    let terrain = terrain_graph();
    assert!(terrain.outputs().normal_world.is_none());
    assert!(terrain.outputs().roughness.is_none());
    let ordinary = xor_asset::shared_material_graph_program(Arc::new(MaterialGraph::new(
        vec![Node {
            id: 0,
            operation: Op::Constant {
                value: Value::Vec3([0.5; 3]),
            },
        }],
        Output {
            base_color: Some(0),
            ..Default::default()
        },
    )))
    .unwrap();
    let terrain = xor_asset::CompiledMaterialProgram::from_graph(terrain);
    let ordinary = xor_asset::CompiledMaterialProgram::from_graph(ordinary);
    assert!(program_affects_surface(&terrain));
    assert!(
        !program_affects_surface(&ordinary),
        "普通base-only图保持原AOV直通资格"
    );
    for storage in [false, true] {
        let original = super::super::shader::source_for_quality_layout(
            storage,
            true,
            true,
            crate::canvas::CanvasAuxiliaryOutputs {
                depth: true,
                normal_roughness: true,
                object_id: false,
                motion_vectors: false,
            },
            false,
            crate::production::SpecularAaMode::Disabled,
        );
        let patched = generate_one(&terrain, ProgramConsumer::SurfaceRoughness, 31)
            .unwrap()
            .apply(original, ProgramConsumer::SurfaceRoughness, storage)
            .unwrap();
        let body = &patched.host()[patched.host().find("@fragment fn fs_surface(").unwrap()..];
        assert!(body.contains("ag_terrain_surface_normal(terrain_frame,original_normal,front)"));
        let module = wgpu::naga::front::wgsl::parse_str(patched.host()).unwrap();
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
    }
}
