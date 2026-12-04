//! 原CPU metadata收费：共享程序只收费目录Arc槽，冷需求capacity包含空余容量。
use super::*;
#[test]
fn empty_mesh_does_not_allocate_program_directory() {
    let mut mesh = SceneMesh::default();
    let before = super::super::super::cpu_preparation::mesh_capacity_bytes(&mesh);
    AuthorMeshPrograms::prepare(&mut mesh, true).unwrap();
    assert!(mesh.author_programs.is_none());
    assert_eq!(
        super::super::super::cpu_preparation::mesh_capacity_bytes(&mesh),
        before
    );
}
#[test]
fn metadata_preflight_rejects_one_byte_short_without_writing_mesh() {
    let mut mesh = SceneMesh::default();
    let graph = xor_asset::MaterialGraph::new(
        vec![xor_asset::MaterialGraphNode {
            id: 0,
            operation: xor_asset::MaterialGraphOperation::Constant {
                value: xor_asset::MaterialGraphValue::Scalar(0.5),
            },
        }],
        xor_asset::MaterialGraphSurfaceOutput {
            roughness: Some(0),
            ..Default::default()
        },
    );
    mesh.material_programs
        .push(Some(xor_asset::CompiledMaterialProgram::from_graph(
            xor_asset::shared_material_graph_program(Arc::new(graph)).unwrap(),
        )));
    let current = super::super::super::cpu_preparation::mesh_capacity_bytes(&mesh);
    let required = current
        + std::mem::size_of::<AuthorMeshPrograms>() as u64
        + std::mem::size_of::<AuthorProgramDirectory>() as u64
        + 4 * std::mem::size_of::<usize>() as u64
        + std::mem::size_of::<Arc<CompiledMaterialProgram>>() as u64;
    assert!(AuthorMeshPrograms::preflight(&mesh, required - 1).is_err());
    AuthorMeshPrograms::preflight(&mesh, required).unwrap();
    assert!(mesh.author_programs.is_none());
}
