use super::*;
use crate::canvas_wgpu::{resource_budget::ResourceBudget, scene::environment::EnvironmentState};

#[test]
fn source_and_target_subranges_layouts_and_resources_are_not_interchangeable() {
    let plan = plan(1024, true, 65_535);
    let first = plan
        .recipes
        .iter()
        .find(|r| r.kind == RecipeKind::Mips)
        .unwrap();
    let shape = BindingShape::for_recipe(first);
    let mut source = first.clone();
    source.params.extent_face_mip[3] += 1;
    assert_ne!(shape, BindingShape::for_recipe(&source));
    let mut target = first.clone();
    target.params.counts_origin[3] += 1;
    assert_ne!(shape, BindingShape::for_recipe(&target));
    let mut kind = first.clone();
    kind.kind = RecipeKind::Prefilter;
    assert_ne!(shape, BindingShape::for_recipe(&kind));
    let mut layer = shape;
    layer.textures[2].as_mut().unwrap().first_layer += 1;
    assert_ne!(shape, layer);
    let mut dimension = shape;
    dimension.textures[2].as_mut().unwrap().dimension = wgpu::TextureViewDimension::Cube;
    assert_ne!(shape, dimension);
}

fn state() -> EnvironmentState {
    EnvironmentState::new(
        EnvironmentCapabilities::new(Default::default(), wgpu::Features::empty()),
        ResourceBudget::with_initial(256 * 1024 * 1024, 0).0,
        DEFAULT_MAX_EVALUATIONS,
    )
}

#[test]
fn force_is_fresh_only_and_once_locked_for_both_reference_and_candidate() {
    for reuse in [false, true] {
        let mut state = state();
        assert_eq!(state.binding_reuse, CookBindingReuse::PerRecipe);
        state.test_force_cook_binding_reuse(reuse).unwrap();
        let selected = state.binding_reuse;
        assert!(state.test_force_cook_binding_reuse(!reuse).is_err());
        assert_eq!(state.binding_reuse, selected);
        assert!(state.binding_force_locked);
        assert_eq!(state.budget.used_bytes(), 0);
    }
}

#[test]
fn unrelated_live_reservation_rejects_force_without_mutating_or_refunding_it() {
    let mut state = state();
    let reserve = state.budget.reserve(1).unwrap();
    assert!(state.test_force_cook_binding_reuse(true).is_err());
    assert_eq!(state.budget.used_bytes(), 1);
    assert!(!state.binding_force_locked);
    assert_eq!(state.binding_reuse, CookBindingReuse::PerRecipe);
    drop(reserve);
    state.test_force_cook_binding_reuse(true).unwrap();
    assert_eq!(state.binding_reuse, CookBindingReuse::PerScratch);
}
