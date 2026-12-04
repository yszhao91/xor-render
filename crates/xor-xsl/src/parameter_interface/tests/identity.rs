use super::*;
use MaterialParameterValue as Value;

#[test]
fn declaration_order_does_not_change_layout_full_identity_or_wire() {
    let a = declaration("风速", Value::F32(-0.0));
    let b = declaration("enabled", Value::Bool(true));
    let first = interface(vec![a.clone(), b.clone()]);
    let second = interface(vec![b, a]);
    assert_eq!(first, second);
    assert_eq!(first.layout_digest(), second.layout_digest());
    assert_eq!(first.canonical_digest(), second.canonical_digest());
    assert_eq!(
        serde_json::to_string(&first).unwrap(),
        serde_json::to_string(&second).unwrap()
    );
}

#[test]
fn default_edits_change_full_identity_but_not_layout() {
    let first = interface(vec![declaration("gain", Value::F32(0.5))]);
    let second = interface(vec![declaration("gain", Value::F32(0.6))]);
    assert_eq!(first.layout_digest(), second.layout_digest());
    assert_ne!(first.canonical_digest(), second.canonical_digest());
    let positive = interface(vec![declaration("gain", Value::F32(0.0))]);
    let negative = interface(vec![declaration("gain", Value::F32(-0.0))]);
    assert_eq!(positive.layout_digest(), negative.layout_digest());
    assert_ne!(positive.canonical_digest(), negative.canonical_digest());
}

#[test]
fn same_cell_bits_with_different_type_or_different_name_never_share_identity() {
    let signed = interface(vec![declaration("value", Value::I32(-1))]);
    let unsigned = interface(vec![declaration("value", Value::U32(u32::MAX))]);
    let renamed = interface(vec![declaration("other", Value::I32(-1))]);
    assert_eq!(
        signed.default_cells().collect::<Vec<_>>(),
        unsigned.default_cells().collect::<Vec<_>>()
    );
    for other in [&unsigned, &renamed] {
        assert_ne!(signed.layout_digest(), other.layout_digest());
        assert_ne!(signed.canonical_digest(), other.canonical_digest());
    }
}

#[test]
fn interface_capacity_is_exact_shape_and_not_a_second_gpu_or_program_cache() {
    let empty = MaterialParameterInterface::default();
    assert!(empty.declarations().is_empty());
    assert_eq!(empty.payload_bytes(), 0);
    let values = (0..32)
        .map(|index| declaration(&format!("parameter_{index}"), Value::U32(index)))
        .collect();
    let full = interface(values);
    assert_eq!(full.payload_bytes(), 512);
    assert_eq!(full.default_cells().len(), 32);
    assert!(
        full.logical_bytes()
            >= full
                .declarations()
                .iter()
                .map(|value| value.name().len() as u64)
                .sum()
    );
    let too_many = (0..33)
        .map(|index| declaration(&format!("parameter_{index}"), Value::U32(index)))
        .collect();
    assert_eq!(
        MaterialParameterInterface::new(too_many).unwrap_err(),
        MaterialParameterInterfaceError::TooManyDeclarations { count: 33 }
    );
}
