//! V35保留原生作者源并冷编译；Graph/继承/关闭仍沿同一材质目录和历史wire。
use super::*;
use xor_asset::{CompiledMaterialProgram, MaterialProgramArtifact};

pub(super) fn native() -> Arc<CompiledMaterialProgram> {
    xor_asset::compile_material_program(&MaterialProgramArtifact::Wgsl {
        interface: Default::default(),
        abi: xor_xsl::native_wgsl::ABI_VERSION.into(),
        source: Arc::from("fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {var r=XorSurface();r.emissive=p.emissive_color*p.emissive_strength;r.roughness=p.roughness;r.connected=12u;return r;}"),
    }, "package-source.wgsl").unwrap()
}
fn graph() -> Arc<CompiledMaterialProgram> {
    use xor_asset::{
        MaterialGraph, MaterialGraphNode, MaterialGraphOperation as Op, MaterialGraphSurfaceOutput,
        MaterialGraphValue,
    };
    let source = Arc::new(MaterialGraph::new(
        vec![MaterialGraphNode {
            id: 1,
            operation: Op::Constant {
                value: MaterialGraphValue::Scalar(0.3),
            },
        }],
        MaterialGraphSurfaceOutput {
            roughness: Some(1),
            ..Default::default()
        },
    ));
    xor_asset::compile_material_program(
        &MaterialProgramArtifact::Graph { graph: source },
        "package-graph",
    )
    .unwrap()
}
pub(super) fn base(key: &str, program: Arc<CompiledMaterialProgram>) -> RenderMaterialAsset {
    RenderMaterialAsset {
        named_parameters: Default::default(),
        key: key.into(),
        revision: 1,
        label: key.into(),
        surface: Default::default(),
        textures: Default::default(),
        program: Some(xor_asset::ReadyMaterialProgram::from_surface(program)),
    }
}
fn instance(
    key: &str,
    parent: &str,
    program: Option<MaterialProgramOverride>,
) -> RenderMaterialInstanceAsset {
    RenderMaterialInstanceAsset {
        key: key.into(),
        revision: 2,
        label: key.into(),
        parent: parent.into(),
        overrides: RenderMaterialOverrides {
            program,
            ..Default::default()
        },
    }
}

#[test]
fn v35_native_and_graph_source_free_roundtrip_inherits_replaces_and_disables() {
    let native = native();
    let graph = graph();
    let assets = RenderAssetSnapshot {
        materials: vec![base("native", native.clone()), base("graph", graph.clone())],
        material_instances: vec![
            instance("inherit", "native", None),
            instance("off", "native", Some(MaterialProgramOverride::Disabled)),
            instance(
                "graph-child",
                "native",
                Some(MaterialProgramOverride::Program(graph.clone())),
            ),
            instance(
                "native-child",
                "graph",
                Some(MaterialProgramOverride::Program(native.clone())),
            ),
        ],
        ..Default::default()
    };
    let options = RuntimeRenderOptions::default();
    let limits = RenderAssetPackageLimits::default();
    let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
    let expected = [native.digest(), graph.digest()];
    drop(assets);
    drop(native);
    drop(graph);
    // 无路径/源文件读取，也不接收可信IR；只从包内Artifact重验编译。
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
    assert_eq!(
        loaded.package_version,
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert_eq!(
        loaded.stats.decoded_unique_payload_bytes,
        encoded.stats().decoded_unique_payload_bytes
    );
    let library = CompiledMaterialLibrary::compile(&loaded.assets);
    assert!(library.issues().is_empty(), "{:?}", library.issues());
    for (key, digest, is_graph) in [
        ("native", expected[0], false),
        ("inherit", expected[0], false),
        ("native-child", expected[0], false),
        ("graph", expected[1], true),
        ("graph-child", expected[1], true),
    ] {
        let p = library.get(key).unwrap().program.as_ref().unwrap();
        assert_eq!(p.digest(), digest);
        assert_eq!(p.as_graph().is_some(), is_graph);
    }
    assert!(library.get("off").unwrap().program.is_none());
    assert!(Arc::ptr_eq(
        library.get("native").unwrap().program.as_ref().unwrap(),
        library.get("inherit").unwrap().program.as_ref().unwrap()
    ));
    let again = encode_render_asset_package(&loaded.assets, &loaded.options, limits).unwrap();
    assert_eq!(again.metadata(), encoded.metadata());
    assert_eq!(again.payload(), encoded.payload());
}

#[test]
fn current_graph_tags_preserve_author_bytes_and_override_states() {
    use super::super::{io::Writer, wire::material_program};
    let program = graph();
    let source =
        super::super::graph_source::encode(program.as_graph().unwrap().author_graph()).unwrap();
    {
        let mut expected = vec![1];
        expected.extend_from_slice(&(source.len() as u32).to_le_bytes());
        expected.extend_from_slice(&source);
        let mut w = Writer::new(1 << 20);
        material_program::write(
            &mut w,
            &Some(xor_asset::ReadyMaterialProgram::from_surface(
                program.clone(),
            )),
        )
        .unwrap();
        assert_eq!(w.finish(), expected);
        expected[0] = 2;
        let mut w = Writer::new(1 << 20);
        material_program::write_override(
            &mut w,
            &Some(MaterialProgramOverride::Program(program.clone())),
        )
        .unwrap();
        assert_eq!(w.finish(), expected);
        let mut w = Writer::new(1 << 20);
        material_program::write_override(&mut w, &Some(MaterialProgramOverride::Disabled)).unwrap();
        assert_eq!(w.finish(), [1]);
        let mut w = Writer::new(1 << 20);
        material_program::write_override(&mut w, &None).unwrap();
        assert_eq!(w.finish(), [0]);
    }
}
