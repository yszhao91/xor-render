//! 24格交错三前端覆盖8连接×三原材质；小边界门另验逐字段非法回退和真实IBL。
use super::*;
fn check(attributes: bool, ibl: bool, raw_group: Option<usize>) {
    let context = base::context(attributes);
    let f = fixture::input(
        if ibl {
            cases::boundaries()
        } else {
            cases::matrix()
                .into_iter()
                .filter(|case| Some(case.raw) == raw_group)
                .collect()
        },
        ibl,
    );
    let mut label = format!("typed-python-optics-attributes{attributes}-ibl{ibl}");
    if let Some(group) = raw_group {
        label.push_str(&format!("-raw{group}"));
    }
    // 原目录每Renderer最多16程序；保24总case，按三种原材质每组8个，不抬生产上限。
    let program_count_limit = if ibl { 13 } else { 8 };
    assert_eq!(f.cases.len(), program_count_limit);
    let mut renderer = fixture::renderer(&context, &f.actual, &f.assets);
    let observed = fixture::draw(
        &mut renderer,
        &context,
        &f.actual,
        &format!("{label}-actual"),
    );
    let mut reference = fixture::renderer(&context, &f.reference, &f.assets);
    let expected = fixture::draw(
        &mut reference,
        &context,
        &f.reference,
        &format!("{label}-builtin"),
    );
    capture::equal_surface(&observed, &expected);
    support::visible(&observed, f.cases.len());
    assert_eq!(renderer.scene.pipelines.storage_instances, !attributes);
    if ibl {
        assert!(renderer.diagnostics().environment.ready);
    }
    let digest = super::super::super::fixture::digest(&renderer);
    let program_count = renderer
        .scene
        .mesh
        .author_programs
        .as_ref()
        .map(|p| &p.directory)
        .unwrap()
        .programs()
        .len();
    assert!(program_count <= program_count_limit);
    let live = renderer.scene.pipelines.author_programs.counter.live();
    assert!(live > 0);
    let stable = fixture::draw(
        &mut renderer,
        &context,
        &f.actual,
        &format!("{label}-stable"),
    );
    capture::equal_surface(&stable, &expected);
    assert_eq!(super::super::super::fixture::digest(&renderer), digest);
    assert_eq!(
        renderer.scene.pipelines.author_programs.counter.live(),
        live
    );
    assert_eq!(
        renderer
            .diagnostics()
            .scene_programs
            .frame_created_pipelines,
        0
    );
    fact(
        &format!("{label}-facts"),
        serde_json::json!({
            "attributes":attributes,"ibl":ibl,"raw_group":raw_group,"actual_programs":program_count,"cases":f.cases.iter().map(|c|serde_json::json!({
                "mask":c.mask,"valid":c.valid,"raw":c.raw,"frontend":(["graph","python","native"][c.language]),
                "raw_read":c.raw_read,"output":format!("{:?}",c.values),"expected":cases::expected(*c)
            })).collect::<Vec<_>>(),"visible_ids":f.cases.len(),"program_digest":digest,
            "diagnostics":renderer.diagnostics(),"independent_reference":"手写一次有效Specular/IOR，参考无Spec纹理/程序"
        }),
    );
}
#[test]
#[ignore = "真实GPU：8连接×None/KHR/双纹理、三前端交错、Storage/Attrs原Main/AOV"]
fn typed_python_gpu_optics_connections_use_once_composed_effective_values() {
    for attributes in [false, true] {
        for group in 0..3 {
            check(attributes, false, Some(group));
        }
    }
}
#[test]
#[ignore = "真实GPU：零/HDR/IOR边界与逐字段非法回退、原真实IBL、稳定PSO"]
fn typed_python_gpu_optics_boundaries_reach_real_ibl_and_field_fallbacks() {
    for attributes in [false, true] {
        check(attributes, true, None);
    }
}
