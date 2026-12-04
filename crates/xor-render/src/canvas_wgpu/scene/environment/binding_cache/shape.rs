//! 纯recipe描述只用于装配/合同；真实缓存键还包含全部GPU资源及layout身份。
use super::super::recipes::{Recipe, RecipeKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum LayoutRole {
    Panorama,
    Cube,
    Projection,
    Diffuse,
    Dfg,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum TextureRole {
    Panorama,
    SourceCube,
    Radiance,
    Directions,
    Diffuse,
    Prefilter,
    Dfg,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum SamplerRole {
    Panorama,
    Cube,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct ViewShape {
    pub resource: TextureRole,
    pub dimension: wgpu::TextureViewDimension,
    pub first_mip: u32,
    /// None表示完整源链；最终实际键会解析为Texture的真实mip数。
    pub mip_count: Option<u32>,
    pub first_layer: u32,
    pub layer_count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct BindingShape {
    pub layout: LayoutRole,
    pub textures: [Option<ViewShape>; 3],
    pub sampler: Option<SamplerRole>,
}

impl BindingShape {
    pub(super) fn for_recipe(recipe: &Recipe) -> Self {
        use TextureRole as T;
        use wgpu::TextureViewDimension as D;
        let one = |resource, dimension, mip, layers| {
            Some(ViewShape {
                resource,
                dimension,
                first_mip: mip,
                mip_count: Some(1),
                first_layer: 0,
                layer_count: layers,
            })
        };
        let source_mip = recipe.params.extent_face_mip[3];
        let target_mip = recipe.params.counts_origin[3];
        match recipe.kind {
            RecipeKind::Convert => Self {
                layout: LayoutRole::Panorama,
                textures: [
                    one(T::Panorama, D::D2, 0, 1),
                    None,
                    one(T::SourceCube, D::D2Array, target_mip, 6),
                ],
                sampler: Some(SamplerRole::Panorama),
            },
            RecipeKind::Mips => Self {
                layout: LayoutRole::Cube,
                textures: [
                    one(T::SourceCube, D::Cube, source_mip, 6),
                    None,
                    one(T::SourceCube, D::D2Array, target_mip, 6),
                ],
                sampler: Some(SamplerRole::Cube),
            },
            RecipeKind::Projection => Self {
                layout: LayoutRole::Projection,
                textures: [
                    one(T::SourceCube, D::D2Array, source_mip, 6),
                    one(T::Directions, D::D2Array, 0, 6),
                    one(T::Radiance, D::D2Array, 0, 6),
                ],
                sampler: None,
            },
            RecipeKind::Diffuse => Self {
                layout: LayoutRole::Diffuse,
                textures: [
                    one(T::Radiance, D::D2Array, 0, 6),
                    one(T::Directions, D::D2Array, 0, 6),
                    one(T::Diffuse, D::D2Array, target_mip, 6),
                ],
                sampler: None,
            },
            RecipeKind::Prefilter => {
                let mut source = one(T::SourceCube, D::Cube, 0, 6).unwrap();
                source.mip_count = None;
                Self {
                    layout: LayoutRole::Cube,
                    textures: [
                        Some(source),
                        None,
                        one(T::Prefilter, D::D2Array, target_mip, 6),
                    ],
                    sampler: Some(SamplerRole::Cube),
                }
            }
            RecipeKind::Dfg => Self {
                layout: LayoutRole::Dfg,
                textures: [None, None, one(T::Dfg, D::D2, target_mip, 1)],
                sampler: None,
            },
        }
    }
}
