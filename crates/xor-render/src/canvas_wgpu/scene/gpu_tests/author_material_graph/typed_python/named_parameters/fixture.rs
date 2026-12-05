//! 参数夹具只装配作者数据；oracle为独立手算常量，不运行前端或绑定求值器。
use super::*;
use crate::production::{
    RenderMaterialInstanceAsset, RenderMaterialOverrides, RenderMaterialSurface,
};
use xor_xsl::{
    MaterialParameterOverride as Override, MaterialParameterOverrides, MaterialParameterValue as P,
};
const SOURCE: &str = r#"
enabled = parameter("enabled", bool, default=True)
signed_value = parameter("signed", i32, default=-3)
mask = parameter("mask", u32, default=u32(16777217))
gain = parameter("gain", f32, default=0.5)
coord = parameter("coord", vec2, default=vec2(0.25, 0.5))
tint = parameter("tint", vec3, default=vec3(0.5, 0.25, 0.125))
weights = parameter("weights", vec4, default=vec4(0.125, 0.25, 0.5, 1.0))
def material():
    gate = 1.0 if enabled else 0.5
    # 16777217超过f32连续整数范围；先在u32模2，才能得到正确奇偶结果。
    odd = float(mask % u32(2))
    color = vec3(gate * gain + coord.x + tint.x * weights.x,
        odd * tint.y + weights.y, float(signed_value + 4) * tint.z + weights.z)
    return surface(emissive=color, roughness=coord.y * weights.w)
"#;
pub(super) struct Fixture {
    pub actual: CanvasSceneSnapshot,
    pub reference: CanvasSceneSnapshot,
    pub assets: RenderAssetSnapshot,
    pub program: Arc<xor_asset::CompiledMaterialProgram>,
}
fn values(index: usize) -> [(&'static str, P); 7] {
    match index {
        0 => [
            ("enabled", P::Bool(true)),
            ("signed", P::I32(-3)),
            ("mask", P::U32(16777217)),
            ("gain", P::F32(0.5)),
            ("coord", P::Vec2([0.25, 0.5])),
            ("tint", P::Vec3([0.5, 0.25, 0.125])),
            ("weights", P::Vec4([0.125, 0.25, 0.5, 1.0])),
        ],
        1 => [
            ("enabled", P::Bool(false)),
            ("signed", P::I32(-2)),
            ("mask", P::U32(16777218)),
            ("gain", P::F32(1.0)),
            ("coord", P::Vec2([0.5, 0.25])),
            ("tint", P::Vec3([1.0, 0.5, 0.25])),
            ("weights", P::Vec4([0.25, 0.125, 0.25, 1.0])),
        ],
        2 => [
            ("enabled", P::Bool(true)),
            ("signed", P::I32(-1)),
            ("mask", P::U32(16777219)),
            ("gain", P::F32(0.125)),
            ("coord", P::Vec2([0.125, 0.75])),
            ("tint", P::Vec3([0.25, 0.5, 1.0])),
            ("weights", P::Vec4([0.5, 0.125, 0.25, 1.0])),
        ],
        _ => unreachable!(),
    }
}
fn overrides(index: usize, gain: Option<f32>) -> MaterialParameterOverrides {
    MaterialParameterOverrides::new(
        values(index)
            .into_iter()
            .map(|(name, value)| Override::Set {
                name: name.into(),
                value: if name == "gain" {
                    gain.map_or(value, P::F32)
                } else {
                    value
                },
            })
            .collect(),
    )
    .unwrap()
}
fn instance(index: usize) -> RenderMaterialInstanceAsset {
    RenderMaterialInstanceAsset {
        key: format!("named-instance-{index}"),
        revision: 1,
        label: format!("Named {index}"),
        parent: "named-parent".into(),
        overrides: RenderMaterialOverrides {
            named_parameters: overrides(index, None),
            ..Default::default()
        },
    }
}
fn surface(index: usize) -> RenderMaterialSurface {
    let (emissive, roughness) = match index {
        0 => ([0.8125, 0.5, 0.625], 0.5),
        1 => ([1.25, 0.125, 0.75], 0.25),
        2 => ([0.375, 0.625, 3.25], 0.75),
        _ => unreachable!(),
    };
    RenderMaterialSurface {
        emissive_color: emissive,
        emissive_strength: 1.0,
        roughness,
        ..Default::default()
    }
}
pub(super) fn fixture() -> Fixture {
    let (mut actual, mut reference, mut assets) = super::super::fixture::sources(0.5, [1.0; 3]);
    let object = actual.objects[0].clone();
    actual.objects = (0..2)
        .map(|index| {
            let mut object = object.clone();
            object.id = format!("named-object-{index}");
            object.position = [if index == 0 { -1.2 } else { 1.2 }, 0.0, 0.0];
            object.scale = [0.4, 0.65, 1.0];
            support::bind(&mut object, &format!("named-instance-{index}"));
            object
        })
        .collect();
    reference.objects = actual.objects.clone();
    for (index, object) in reference.objects.iter_mut().enumerate() {
        object.material = Default::default();
        object.material.inline_surface = surface(index);
    }
    let program = support::compiled(SOURCE);
    assert_eq!(
        program.parameter_interface().unwrap().declarations().len(),
        7
    );
    assets.materials.push(support::material(
        "named-parent",
        RenderMaterialSurface {
            emissive_strength: 1.0,
            ..Default::default()
        },
        Default::default(),
        program.clone(),
    ));
    assets.material_instances.extend((0..2).map(instance));
    Fixture {
        actual,
        reference,
        assets,
        program,
    }
}
pub(super) fn change_gain(f: &mut Fixture, gain: f32, expected_red: f32) {
    f.assets.material_instances[0].revision += 1;
    f.assets.material_instances[0].overrides.named_parameters = overrides(0, Some(gain));
    f.reference.objects[0]
        .material
        .inline_surface
        .emissive_color[0] = expected_red;
}
pub(super) fn expand(f: &mut Fixture) {
    f.assets.material_instances.push(instance(2));
    let mut object = f.actual.objects[0].clone();
    object.id = "named-object-2".into();
    object.position = [0.0; 3];
    support::bind(&mut object, "named-instance-2");
    f.actual.objects.push(object.clone());
    object.material = Default::default();
    object.material.inline_surface = surface(2);
    f.reference.objects.push(object);
}
