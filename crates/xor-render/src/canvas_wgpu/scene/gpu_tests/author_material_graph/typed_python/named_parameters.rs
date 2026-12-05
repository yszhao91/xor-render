//! 同程序不同XMT式实例的真实typed银行；独立Main/AOV、COW和原Owner额度。
use super::*;
mod fixture;
mod lifecycle;
mod same_revision;
use fixture::fixture;

#[test]
#[ignore = "真实GPU：七类型命名参数、Storage合批/Attributes分组及内建Main/AOV独立oracle"]
fn typed_python_gpu_named_parameters_preserve_all_types_and_instance_values() {
    for attributes in [false, true] {
        let context = base::context(attributes);
        let f = fixture();
        let label = format!("typed-python-named-attributes{attributes}");
        let mut renderer = super::fixture::renderer(
            &context,
            0,
            SceneMsaaMode::Disabled,
            64,
            &f.actual,
            &f.assets,
        );
        let observed = super::fixture::draw(
            &mut renderer,
            &context,
            &f.actual,
            &format!("{label}-actual"),
        );
        let expected = super::fixture::reference(
            &context,
            &f.reference,
            &f.assets,
            SceneMsaaMode::Disabled,
            &format!("{label}-builtin"),
        );
        capture::equal_surface(&observed, &expected);
        support::visible(&observed, 2);
        assert_eq!(renderer.scene.pipelines.storage_instances, !attributes);
        let batches = &renderer.scene.mesh.batches;
        assert_eq!(batches.len(), if attributes { 2 } else { 1 });
        assert_eq!(
            batches
                .iter()
                .map(|b| b.instances.end - b.instances.start)
                .sum::<u32>(),
            2
        );
        assert_eq!(
            renderer
                .scene
                .mesh
                .author_programs
                .as_ref()
                .map(|p| &p.directory)
                .unwrap()
                .programs()
                .len(),
            1
        );
        let batch_count = batches.len();
        let bank = renderer
            .scene
            .materials
            .as_ref()
            .unwrap()
            .test_named_bank_owner()
            .unwrap();
        assert_eq!(bank.0.size(), bank.1.bytes());
        let live = renderer.scene.pipelines.author_programs.counter.live();
        let stable = super::fixture::draw(
            &mut renderer,
            &context,
            &f.actual,
            &format!("{label}-stable"),
        );
        capture::equal_surface(&stable, &expected);
        let same = renderer
            .scene
            .materials
            .as_ref()
            .unwrap()
            .test_named_bank_owner()
            .unwrap();
        assert_eq!(bank.0, same.0);
        assert!(bank.1.same_allocation(&same.1));
        assert_eq!(
            renderer
                .diagnostics()
                .scene_programs
                .frame_created_pipelines,
            0
        );
        assert_eq!(
            renderer.scene.pipelines.author_programs.counter.live(),
            live
        );
        fact(
            &format!("{label}-facts"),
            serde_json::json!({
                "attributes":attributes,"types":7,"visible_ids":2,"programs":1,"batches":batch_count,
                "u32_values":[16777217u32,16777218u32],"expected_odd":[1,0],
                "named_bank_bytes":same.1.bytes(),"bank_reused":true,
                "diagnostics":renderer.diagnostics(),"program_digest":f.program.digest(),
            }),
        );
    }
}
