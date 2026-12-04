use super::*;
use crate::production::{
    RenderMaterialAsset, RenderMaterialInstanceAsset, RenderMaterialOverrides,
    RenderMaterialSurface,
};

#[test]
fn instance_inherits_and_overrides_parent() {
    let snapshot = RenderAssetSnapshot {
        materials: vec![material("base")],
        material_instances: vec![RenderMaterialInstanceAsset {
            key: "red".into(),
            revision: 2,
            label: "Red".into(),
            parent: "base".into(),
            overrides: RenderMaterialOverrides {
                base_color: Some([0.8, 0.0, 0.0, 1.0]),
                roughness: Some(0.2),
                ..Default::default()
            },
        }],
        ..Default::default()
    };
    let library = CompiledMaterialLibrary::compile(&snapshot);
    let resolved = library.get("red").unwrap();
    assert_eq!(resolved.surface.base_color, [0.8, 0.0, 0.0, 1.0]);
    assert_eq!(resolved.surface.roughness, 0.2);
    assert_eq!(resolved.surface.metallic, 0.0);
}

#[test]
fn cycles_are_isolated_as_issues() {
    let instance = |key: &str, parent: &str| RenderMaterialInstanceAsset {
        key: key.into(),
        revision: 1,
        label: key.into(),
        parent: parent.into(),
        overrides: RenderMaterialOverrides::default(),
    };
    let snapshot = RenderAssetSnapshot {
        material_instances: vec![instance("a", "b"), instance("b", "a")],
        ..Default::default()
    };
    let library = CompiledMaterialLibrary::compile(&snapshot);
    assert!(library.is_empty());
    assert!(!library.issues().is_empty());
}

fn material(key: &str) -> RenderMaterialAsset {
    RenderMaterialAsset {
        named_parameters: Default::default(),
        program: None,
        key: key.into(),
        revision: 1,
        label: key.into(),
        surface: RenderMaterialSurface::default(),
        textures: Default::default(),
    }
}
