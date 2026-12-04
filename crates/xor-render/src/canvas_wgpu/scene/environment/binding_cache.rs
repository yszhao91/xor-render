//! 仅当前scratch创建期间的借用键；不持全局GPU句柄，不改变每dispatch动态参数。
use super::{recipe_bindings::RecipeBindings, recipes::Recipe};
use std::collections::HashMap;

mod key;
#[cfg(test)]
pub(super) mod observation;
pub(super) mod shape;
#[cfg(test)]
mod tests;

/// 候选始终显式选择，生产默认保持原逐recipe创建。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum CookBindingReuse {
    #[default]
    PerRecipe,
    PerScratch,
}

impl CookBindingReuse {
    pub(super) fn from_reuse(reuse: bool) -> Self {
        if reuse {
            Self::PerScratch
        } else {
            Self::PerRecipe
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct CookBindingCreation {
    pub mode: CookBindingReuse,
    pub created_groups: u32,
}

pub(super) struct CookBindingCache<'a> {
    mode: CookBindingReuse,
    groups: HashMap<key::CookBindingKey<'a>, wgpu::BindGroup>,
    created: u32,
}

impl<'a> CookBindingCache<'a> {
    pub(super) fn new(mode: CookBindingReuse) -> Self {
        Self {
            mode,
            groups: HashMap::new(),
            created: 0,
        }
    }

    pub(super) fn bind(
        &mut self,
        device: &wgpu::Device,
        bindings: &RecipeBindings<'a>,
        recipe: &Recipe,
    ) -> wgpu::BindGroup {
        if self.mode == CookBindingReuse::PerRecipe {
            self.created += 1;
            return bindings.create(device, recipe);
        }
        let key = key::CookBindingKey::new(bindings, recipe);
        let created = &mut self.created;
        self.groups
            .entry(key)
            .or_insert_with(|| {
                *created += 1;
                key.create(device, recipe.kind.label())
            })
            .clone()
    }

    pub(super) fn creation(&self) -> CookBindingCreation {
        CookBindingCreation {
            mode: self.mode,
            created_groups: self.created,
        }
    }
}
