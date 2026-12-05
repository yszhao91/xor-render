//! 纯布局检查不同覆盖、真实Attrs偏移和Storage row；GPU由独立图像验收覆盖。
use super::*;
use crate::{
    canvas_wgpu::scene::{materials::MaterialParameters, mesh::SceneMesh},
    production::{RenderMaterialSurface, ResolvedRenderMaterial},
};
use xor_xsl::{
    MaterialParameterBindings as Bindings, MaterialParameterDeclaration as Declaration,
    MaterialParameterInterface as Interface, MaterialParameterOverride as Op,
    MaterialParameterOverrides as Overrides, MaterialParameterValue as Value,
};
fn bindings(value: f32) -> Bindings {
    let interface = Interface::new(vec![
        Declaration::new("gain".into(), Value::F32(0.4)).unwrap()
    ])
    .unwrap();
    Bindings::resolve(
        &interface,
        None,
        &Overrides::new(vec![Op::Set {
            name: "gain".into(),
            value: Value::F32(value),
        }])
        .unwrap(),
    )
    .unwrap()
}
#[test]
fn storage_and_attributes_preserve_actual_per_material_row_and_equal_value_aliases() {
    for storage in [true, false] {
        let mut mesh = SceneMesh {
            material_parameters: vec![
                MaterialParameters::from(&RenderMaterialSurface::default());
                3
            ],
            material_named_bindings: vec![bindings(0.2), bindings(0.8), bindings(0.2)],
            ..Default::default()
        };
        prepare_mesh(&mut mesh, storage, 256, 4096).unwrap();
        let a = mesh.material_parameters[0].named_parameters;
        let b = mesh.material_parameters[1].named_parameters;
        assert_eq!(a, mesh.material_parameters[2].named_parameters);
        assert_ne!(a[0], b[0]);
        assert_eq!(a[1], 1);
        assert_eq!(
            mesh.named_parameter_cells[a[0] as usize][0],
            0.2f32.to_bits()
        );
        assert_eq!(
            mesh.named_parameter_cells[b[0] as usize][0],
            0.8f32.to_bits()
        );
        if !storage {
            assert_eq!(a[0] * 16 % 256, 0);
            assert_eq!(b[0] * 16 % 256, 0);
            assert_eq!(b[0] - a[0], 32);
        }
    }
}
#[test]
fn abi9_keeps_float_prefix_and_explicit_descriptor_without_false_nan_check() {
    assert_eq!(MaterialParameters::BYTE_SIZE, 224);
    assert_eq!(
        std::mem::offset_of!(MaterialParameters, named_parameters),
        208
    );
    let mut material =
        MaterialParameters::from(&ResolvedRenderMaterial::inline("plain", Default::default()));
    material.named_parameters = [0, u32::MAX, 0x7fc00000, u32::MAX];
    assert!(
        material.is_finite(),
        "descriptor是整数ABI，不能误按浮点NaN检查"
    );
}
