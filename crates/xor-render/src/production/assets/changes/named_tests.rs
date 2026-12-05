//! 同修订named变更仍沿原分类发布；值比较复用原类型DTO，继承由原材质库求解。
use super::*;
use xor_xsl::{
    MaterialParameterDeclaration as Declaration, MaterialParameterInterface as Interface,
    MaterialParameterOverride as Operation, MaterialParameterOverrides as Overrides,
    MaterialParameterValue as Value,
};

const ROWS: [(&str, Value); 7] = [
    ("enabled", Value::Bool(true)),
    ("index", Value::I32(-1)),
    ("mask", Value::U32(3)),
    ("gain", Value::F32(0.25)),
    ("uv", Value::Vec2([0.25, 0.5])),
    ("tint", Value::Vec3([0.25, 0.5, 0.75])),
    ("weights", Value::Vec4([0.25, 0.5, 0.75, 1.0])),
];

fn operations(values: impl IntoIterator<Item = (&'static str, Value)>) -> Overrides {
    Overrides::new(
        values
            .into_iter()
            .map(|(name, value)| Operation::Set {
                name: name.into(),
                value,
            })
            .collect(),
    )
    .unwrap()
}

fn sources() -> RenderAssetSnapshot {
    let mut source = input();
    let interface = Interface::new(
        ROWS.into_iter()
            .map(|(name, value)| Declaration::new(name.into(), value).unwrap())
            .collect(),
    )
    .unwrap();
    let artifact = xor_asset::MaterialProgramArtifact::Wgsl {
        abi: xor_xsl::native_wgsl::ABI_VERSION.into(),
        source: Arc::from(
            "fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{            var r=XorSurface();r.roughness=xsl_parameter_6761696e_value(p);            r.connected=4u;return r;}",
        ),
        interface: Arc::new(interface),
    };
    let program =
        xor_asset::compile_material_program(&artifact, "asset-change-named.wgsl").unwrap();
    source.materials[0].program = Some(xor_asset::ReadyMaterialProgram::from_surface(program));
    source.materials[0].named_parameters = operations(ROWS);
    source
}

fn assert_full(old: &RenderAssetSnapshot, next: &RenderAssetSnapshot) {
    assert_eq!(old.materials[0].revision, next.materials[0].revision);
    assert_eq!(
        old.material_instances[0].revision,
        next.material_instances[0].revision
    );
    let changed = old.render_asset_changes(next);
    assert!(!changed.is_empty());
    assert!(changed.requires_scene_rebuild());
    assert!(changed.changes_shadow_inputs());
    assert!(!changed.changes_shadow_textures());
    assert!(!changed.environments);
    let (mut scene, mut textures) = (false, false);
    changed.mark_pending(&mut scene, &mut textures);
    assert!(scene && !textures);
    next.render_asset_changes(next)
        .mark_pending(&mut scene, &mut textures);
    assert!(scene && !textures, "后续无变化不能清掉尚未提交的材质更新");
}

fn parameter(source: &RenderAssetSnapshot, key: &str, name: &str) -> Value {
    let library = CompiledMaterialLibrary::compile(source);
    assert!(library.issues().is_empty(), "{:?}", library.issues());
    let material = library.get(key).unwrap();
    let interface = material
        .program
        .as_ref()
        .unwrap()
        .parameter_interface()
        .unwrap();
    let slot = interface.slot(name).unwrap();
    Value::from_cell(
        interface.declarations()[slot].value_type(),
        material.named_parameters.cells()[slot],
    )
    .unwrap()
}

#[test]
fn same_revision_base_and_instance_named_values_invalidate_original_scene_classification() {
    let old = sources();
    let replacements = [
        ("enabled", Value::Bool(false)),
        ("index", Value::I32(i32::MIN)),
        ("mask", Value::U32(u32::MAX)),
        ("gain", Value::F32(0.75)),
        ("uv", Value::Vec2([1.0, 0.5])),
        ("tint", Value::Vec3([1.0, 0.5, 0.75])),
        ("weights", Value::Vec4([1.0, 0.5, 0.75, 1.0])),
    ];
    for (name, value) in replacements {
        let mut base = old.clone();
        let mut rows = ROWS;
        rows.iter_mut().find(|(key, _)| *key == name).unwrap().1 = value.clone();
        base.materials[0].named_parameters = operations(rows);
        assert_full(&old, &base);
        assert_eq!(parameter(&base, "material", name), value);
        assert_eq!(parameter(&base, "instance", name), value);

        let mut child = old.clone();
        child.material_instances[0].overrides.named_parameters =
            operations([(name, value.clone())]);
        assert_full(&old, &child);
        assert_eq!(parameter(&child, "instance", name), value);
    }
}

#[test]
fn same_numeric_set_reset_and_inherit_are_distinct_material_descriptors_at_same_revision() {
    let mut source = sources();
    source.materials[0].named_parameters = operations([("gain", Value::F32(0.75))]);
    let mut local = source.clone();
    local.material_instances[0].overrides.named_parameters =
        operations([("gain", Value::F32(0.25))]);
    let mut reset = local.clone();
    reset.material_instances[0].overrides.named_parameters =
        Overrides::new(vec![Operation::Reset {
            name: "gain".into(),
        }])
        .unwrap();
    assert_full(&local, &reset);
    assert_eq!(parameter(&local, "instance", "gain"), Value::F32(0.25));
    assert_eq!(parameter(&reset, "instance", "gain"), Value::F32(0.25));
    assert_full(&reset, &source);
    assert_eq!(parameter(&source, "instance", "gain"), Value::F32(0.75));

    let mut default_base = source.clone();
    default_base.materials[0].named_parameters = operations([("gain", Value::F32(0.25))]);
    let mut reset_base = default_base.clone();
    reset_base.materials[0].named_parameters = Overrides::new(vec![Operation::Reset {
        name: "gain".into(),
    }])
    .unwrap();
    let mut inherit_base = default_base.clone();
    inherit_base.materials[0].named_parameters = Overrides::default();
    assert_full(&default_base, &reset_base);
    assert_full(&reset_base, &inherit_base);
    assert_eq!(parameter(&reset_base, "material", "gain"), Value::F32(0.25));
    assert_eq!(
        parameter(&inherit_base, "material", "gain"),
        Value::F32(0.25)
    );
}

#[test]
fn equal_reallocated_named_descriptors_are_no_change_and_signed_zero_preserves_bits() {
    let old = sources();
    let mut same = old.clone();
    same.materials[0].named_parameters = operations(ROWS);
    assert!(old.render_asset_changes(&same).is_empty());
    let mut old = old;
    old.material_instances[0].overrides.named_parameters = operations(ROWS);
    same.material_instances[0].overrides.named_parameters = operations(ROWS);
    assert!(old.render_asset_changes(&same).is_empty());

    let mut positive = sources();
    positive.materials[0].named_parameters = operations([("gain", Value::F32(0.0))]);
    let mut negative = positive.clone();
    negative.materials[0].named_parameters = operations([("gain", Value::F32(-0.0))]);
    assert_full(&positive, &negative);
    assert_eq!(parameter(&negative, "material", "gain"), Value::F32(-0.0));
    negative = positive.clone();
    negative.material_instances[0].overrides.named_parameters =
        operations([("gain", Value::F32(-0.0))]);
    assert_full(&positive, &negative);
    assert_eq!(parameter(&negative, "instance", "gain"), Value::F32(-0.0));
}
