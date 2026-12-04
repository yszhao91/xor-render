//! 同修订号的父材质/实例命名值必须发布；用真实银行读者与内建图像作独立参照。
use super::*;
use xor_xsl::{
    MaterialParameterOverride as Op, MaterialParameterOverrides as Overrides,
    MaterialParameterValue as Value,
};
mod shadow_cache;

#[derive(Clone, Copy, Debug)]
enum Scope {
    Material,
    Instance,
}

fn source(scope: Scope) -> fixture::Fixture {
    let mut f = fixture();
    if matches!(scope, Scope::Material) {
        // 原默认七型与第0实例的初始值相同，父材质直绑仍使用相同独立图像参照。
        support::bind(&mut f.actual.objects[0], "named-parent");
    }
    f
}

fn change(f: &mut fixture::Fixture, scope: Scope, gain: f32, red: f32) {
    let target = match scope {
        Scope::Material => &mut f.assets.materials.last_mut().unwrap().named_parameters,
        Scope::Instance => &mut f.assets.material_instances[0].overrides.named_parameters,
    };
    let mut ops = target
        .operations()
        .iter()
        .filter(|op| op.name() != "gain")
        .cloned()
        .collect::<Vec<_>>();
    ops.push(Op::Set {
        name: "gain".into(),
        value: Value::F32(gain),
    });
    *target = Overrides::new(ops).unwrap();
    f.reference.objects[0]
        .material
        .inline_surface
        .emissive_color[0] = red;
}

fn revisions(f: &fixture::Fixture) -> Vec<(String, u64)> {
    f.assets
        .materials
        .iter()
        .map(|v| (v.key.clone(), v.revision))
        .chain(
            f.assets
                .material_instances
                .iter()
                .map(|v| (v.key.clone(), v.revision)),
        )
        .collect()
}

#[test]
#[ignore = "真实GPU：同修订号父材质和实例命名值热更新，Storage/Attributes银行COW和旧读者"]
fn typed_python_gpu_named_values_without_revision_bump_reach_real_surface() {
    for attributes in [false, true] {
        let context = base::context(attributes);
        for scope in [Scope::Material, Scope::Instance] {
            let mut f = source(scope);
            let origin = revisions(&f);
            let label = format!("named-same-revision-{scope:?}-attrs{attributes}");
            let mut r = super::super::fixture::renderer(
                &context,
                0,
                SceneMsaaMode::Disabled,
                64,
                &f.actual,
                &f.assets,
            );
            let baseline = super::super::fixture::draw(
                &mut r,
                &context,
                &f.actual,
                &format!("{label}-baseline"),
            );
            let reference = super::super::fixture::reference(
                &context,
                &f.reference,
                &f.assets,
                SceneMsaaMode::Disabled,
                &format!("{label}-baseline-builtin"),
            );
            capture::equal_surface(&baseline, &reference);
            support::visible(&baseline, 2);
            let old_bank = r
                .scene
                .materials
                .as_ref()
                .unwrap()
                .test_named_bank_owner()
                .unwrap();
            let digest = super::super::fixture::digest(&r);
            let live = r.scene.pipelines.author_programs.counter.live();
            let retained = capture::encode(
                &mut r,
                &context,
                &super::super::fixture::requests(&f.actual),
            )
            .unwrap();

            // 只改Ready快照的实际命名值，没有set_scene，也不递增任何资产/实例revision。
            change(&mut f, scope, 1.0, 1.3125);
            assert_eq!(revisions(&f), origin);
            assert!(r.set_assets(&f.assets), "同修订号的真实命名更新不能被吞掉");
            let next = capture::encode(
                &mut r,
                &context,
                &super::super::fixture::requests(&f.actual),
            )
            .unwrap();
            let new_bank = r
                .scene
                .materials
                .as_ref()
                .unwrap()
                .test_named_bank_owner()
                .unwrap();
            assert_ne!(old_bank.0, new_bank.0);
            assert!(!old_bank.1.same_allocation(&new_bank.1));
            assert_eq!(
                new_bank.1.bytes(),
                old_bank.1.bytes(),
                "值改不扩声明/实例数"
            );
            assert_eq!(super::super::fixture::digest(&r), digest);
            assert_eq!(r.scene.pipelines.author_programs.counter.live(), live);
            assert_eq!(r.diagnostics().scene_programs.frame_created_pipelines, 0);
            let old = capture::submit(retained, &context, &format!("{label}-old-reader"));
            capture::equal_surface(&old, &baseline);
            let changed = capture::submit(next, &context, &format!("{label}-updated"));
            let expected = super::super::fixture::reference(
                &context,
                &f.reference,
                &f.assets,
                SceneMsaaMode::Disabled,
                &format!("{label}-updated-builtin"),
            );
            capture::equal_surface(&changed, &expected);
            assert_ne!(changed.hdr, baseline.hdr, "命名值必须改变真实输出");
            assert_eq!(changed.lookup, baseline.lookup, "稳定ID目录保持");
            assert_eq!(changed.raw[2], baseline.raw[2], "对象身份不能因命名值重编");
            support::visible(&changed, 2);
            assert!(!r.set_assets(&f.assets), "相同快照保持稳定");
            let stable = super::super::fixture::draw(
                &mut r,
                &context,
                &f.actual,
                &format!("{label}-stable"),
            );
            capture::equal_surface(&stable, &expected);
            let same_bank = r
                .scene
                .materials
                .as_ref()
                .unwrap()
                .test_named_bank_owner()
                .unwrap();
            assert_eq!(same_bank.0, new_bank.0);
            assert!(same_bank.1.same_allocation(&new_bank.1));
            assert_eq!(r.diagnostics().scene_upload_bytes(), 0);
            assert_eq!(r.diagnostics().scene_programs.frame_created_pipelines, 0);
            assert_eq!(r.scene.pipelines.author_programs.counter.live(), live);
            fact(
                &format!("{label}-facts"),
                serde_json::json!({
                    "scope":format!("{scope:?}"),"attributes":attributes,"same_revision":origin,
                    "source_scene_untouched":true,"stable_ids":2,"old_reader_preserved":true,
                    "same_size_cow":true,"bank_bytes":new_bank.1.bytes(),
                    "program_catalog":digest,"program_digest":f.program.digest(),
                    "shared_bank_and_program_reused":true,"diagnostics":r.diagnostics(),
                }),
            );
        }
    }
}
