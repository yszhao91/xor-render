//! 实际材质来源与作者旧序列化共同合同。
use super::CanvasMaterialBinding;

#[test]
fn e75_material_source_keeps_legacy_slots_and_explicit_inline_roundtrip() {
    let mut binding = CanvasMaterialBinding::default();
    let legacy = serde_json::to_value(&binding).unwrap();
    assert!(legacy.get("use_inline").is_none());
    assert!(legacy.get("thin_diffuse_from_alpha").is_none());
    assert_eq!(
        serde_json::from_value::<CanvasMaterialBinding>(legacy.clone()).unwrap(),
        binding
    );
    assert_eq!(binding.selected_key(0, Some("模型默认")), Some("模型默认"));
    binding.slots = vec!["作者槽".into(), "".into(), " ".into()];
    assert_eq!(binding.selected_key(0, Some("模型默认")), Some("作者槽"));
    assert_eq!(binding.selected_key(1, Some("模型默认")), None);
    assert_eq!(binding.selected_key(2, Some("模型默认")), Some(" "));
    assert_eq!(binding.selected_key(9, Some("模型默认")), Some("模型默认"));
    let authors = binding.slots.clone();
    binding.use_inline = true;
    binding.thin_diffuse_from_alpha = true;
    for slot in 0..10 {
        assert_eq!(binding.selected_key(slot, Some("模型默认")), None);
    }
    assert_eq!(binding.slots, authors);
    let stored = serde_json::to_value(&binding).unwrap();
    assert_eq!(stored["use_inline"], true);
    assert_eq!(stored["thin_diffuse_from_alpha"], true);
    assert_eq!(
        serde_json::from_value::<CanvasMaterialBinding>(stored).unwrap(),
        binding
    );
    binding.use_inline = false;
    assert_eq!(binding.selected_key(0, Some("模型默认")), Some("作者槽"));
    let mut invalid = legacy;
    invalid["use_inline"] = serde_json::json!("true");
    assert!(serde_json::from_value::<CanvasMaterialBinding>(invalid).is_err());
}
