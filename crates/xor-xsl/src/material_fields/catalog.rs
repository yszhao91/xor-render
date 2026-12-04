//! 唯一数据表：raw 0..6和8..10，第7项始终属于内部named descriptor。
use super::*;
use crate::MaterialParameterType as T;
use MaterialSurfaceField as S;

const fn field(
    name: &'static str,
    parameter: Option<(usize, T)>,
    surface: Option<(S, usize, T)>,
) -> MaterialFieldDescriptor {
    MaterialFieldDescriptor {
        name,
        parameter: match parameter {
            Some((index, value_type)) => Some(MaterialFieldLocation { index, value_type }),
            None => None,
        },
        surface: match surface {
            Some((field, index, value_type)) => Some(MaterialSurfaceLocation {
                field,
                location: MaterialFieldLocation { index, value_type },
            }),
            None => None,
        },
    }
}
pub(super) const FIELDS: [MaterialFieldDescriptor; 13] = [
    field(
        "base_color",
        Some((0, T::Vec4)),
        Some((S::BaseColor, 0, T::Vec3)),
    ),
    field(
        "metallic",
        Some((1, T::F32)),
        Some((S::Metallic, 1, T::F32)),
    ),
    field(
        "roughness",
        Some((2, T::F32)),
        Some((S::Roughness, 2, T::F32)),
    ),
    field("emissive", None, Some((S::Emissive, 3, T::Vec3))),
    field("occlusion", None, Some((S::Occlusion, 4, T::F32))),
    field("normal_world", None, Some((S::NormalWorld, 5, T::Vec3))),
    field("emissive_color", Some((3, T::Vec3)), None),
    field("emissive_strength", Some((4, T::F32)), None),
    field("normal_scale", Some((5, T::F32)), None),
    field("occlusion_strength", Some((6, T::F32)), None),
    field(
        "specular_factor",
        Some((8, T::F32)),
        Some((S::SpecularFactor, 6, T::F32)),
    ),
    field(
        "specular_color",
        Some((9, T::Vec3)),
        Some((S::SpecularColor, 7, T::Vec3)),
    ),
    field("ior", Some((10, T::F32)), Some((S::Ior, 8, T::F32))),
];
