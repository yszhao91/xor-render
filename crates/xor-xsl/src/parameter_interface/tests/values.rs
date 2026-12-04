use super::*;
use MaterialParameterType as Type;
use MaterialParameterValue as Value;

#[test]
fn scalar_pack_preserves_integer_bits_bool_domain_and_negative_zero() {
    for (value, words) in [
        (Value::Bool(false), [0, 0, 0, 0]),
        (Value::Bool(true), [1, 0, 0, 0]),
        (Value::I32(i32::MIN), [0x8000_0000, 0, 0, 0]),
        (Value::I32(-1), [u32::MAX, 0, 0, 0]),
        (Value::I32(i32::MAX), [0x7fff_ffff, 0, 0, 0]),
        (Value::U32(u32::MAX), [u32::MAX, 0, 0, 0]),
        (Value::F32(-0.0), [0x8000_0000, 0, 0, 0]),
        (Value::F32(f32::from_bits(1)), [1, 0, 0, 0]),
    ] {
        assert_eq!(value.to_cell().unwrap(), words);
        assert_eq!(Value::from_cell(value.value_type(), words).unwrap(), value);
    }
    assert_ne!(Value::F32(-0.0), Value::F32(0.0));
    assert_eq!(
        Value::from_cell(Type::Bool, [2, 0, 0, 0]).unwrap_err(),
        MaterialParameterInterfaceError::InvalidBoolWord(2)
    );
}

#[test]
fn vectors_pack_exact_components_and_zero_all_unused_words() {
    for value in [
        Value::Vec2([-0.0, 1.0]),
        Value::Vec3([1.0, -2.0, 0.5]),
        Value::Vec4([1.0, 2.0, 3.0, f32::MAX]),
    ] {
        let words = value.to_cell().unwrap();
        assert!(
            words[value.value_type().components()..]
                .iter()
                .all(|word| *word == 0)
        );
        assert_eq!(Value::from_cell(value.value_type(), words).unwrap(), value);
    }
    assert_eq!(
        Value::Vec3([1.0, -2.0, 0.5]).to_cell().unwrap(),
        [0x3f80_0000, 0xc000_0000, 0x3f00_0000, 0]
    );
}

#[test]
fn decode_rejects_nonzero_padding_even_when_it_is_float_negative_zero() {
    for value_type in [
        Type::Bool,
        Type::I32,
        Type::U32,
        Type::F32,
        Type::Vec2,
        Type::Vec3,
    ] {
        let word = value_type.components();
        let mut cell = [0; 4];
        cell[word] = 0x8000_0000;
        assert_eq!(
            Value::from_cell(value_type, cell).unwrap_err(),
            MaterialParameterInterfaceError::NonZeroPadding { word }
        );
    }
}

#[test]
fn finite_validation_covers_rust_values_serialization_and_raw_cells() {
    for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for value in [
            Value::F32(invalid),
            Value::Vec2([0.0, invalid]),
            Value::Vec3([0.0, invalid, 0.0]),
            Value::Vec4([0.0, 0.0, 0.0, invalid]),
        ] {
            assert!(value.to_cell().is_err());
            assert!(MaterialParameterDeclaration::new("invalid".into(), value.clone()).is_err());
            assert!(serde_json::to_string(&value).is_err());
        }
        assert!(Value::from_cell(Type::F32, [invalid.to_bits(), 0, 0, 0]).is_err());
        assert!(Value::from_cell(Type::Vec4, [0, 0, invalid.to_bits(), 0]).is_err());
    }
}
