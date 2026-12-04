use super::*;
use MaterialParameterValue as Value;

#[test]
fn names_accept_original_utf8_without_case_nfc_or_whitespace_normalization() {
    let names = ["风速", "A", "a", "e\u{301}", "é", " 前后 "];
    let directory = interface(
        names
            .iter()
            .map(|name| declaration(name, Value::F32(1.0)))
            .collect(),
    );
    assert_eq!(directory.declarations().len(), names.len());
    for name in names {
        assert_eq!(directory.get(name).unwrap().name(), name);
    }
    assert_ne!(
        directory.get("A").unwrap().native_symbol(),
        directory.get("a").unwrap().native_symbol()
    );
    assert_ne!(
        directory.get("e\u{301}").unwrap().native_symbol(),
        directory.get("é").unwrap().native_symbol()
    );
}

#[test]
fn name_byte_boundaries_and_control_characters_are_explicit() {
    for name in ["a".repeat(64), "风".repeat(21), "🌦".repeat(16)] {
        assert!(MaterialParameterDeclaration::new(name, Value::Bool(false)).is_ok());
    }
    for name in [
        String::new(),
        "a".repeat(65),
        "风".repeat(22),
        "🌦".repeat(17),
        "a\n".into(),
        "a\0".into(),
        "a\u{85}".into(),
    ] {
        assert!(MaterialParameterDeclaration::new(name, Value::Bool(false)).is_err());
    }
}

#[test]
fn canonical_sort_and_duplicate_rejection_do_not_silently_overwrite() {
    let directory = interface(vec![
        declaration("z", Value::I32(1)),
        declaration("a", Value::I32(2)),
    ]);
    assert_eq!(
        directory
            .declarations()
            .iter()
            .map(|d| d.name())
            .collect::<Vec<_>>(),
        ["a", "z"]
    );
    assert_eq!(directory.slot("a"), Some(0));
    assert_eq!(directory.slot("missing"), None);
    let duplicate = MaterialParameterInterface::new(vec![
        declaration("a", Value::I32(1)),
        declaration("a", Value::F32(1.0)),
    ]);
    assert_eq!(
        duplicate.unwrap_err(),
        MaterialParameterInterfaceError::DuplicateName("a".into())
    );
}

#[test]
fn native_symbol_depends_on_name_bytes_and_not_current_dense_slot() {
    let first = interface(vec![declaration("风速", Value::F32(1.0))]);
    let second = interface(vec![
        declaration("a", Value::Bool(false)),
        declaration("风速", Value::F32(2.0)),
    ]);
    assert_eq!(first.slot("风速"), Some(0));
    assert_eq!(second.slot("风速"), Some(1));
    let symbol = first.get("风速").unwrap().native_symbol();
    assert_eq!(symbol, "xsl_parameter_e9a38ee9809f_value");
    assert_eq!(symbol, second.get("风速").unwrap().native_symbol());
    let encoded = symbol
        .strip_prefix("xsl_parameter_")
        .unwrap()
        .strip_suffix("_value")
        .unwrap();
    let decoded = encoded
        .as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|bytes| u8::from_str_radix(std::str::from_utf8(bytes).unwrap(), 16).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(String::from_utf8(decoded).unwrap(), "风速");
}
