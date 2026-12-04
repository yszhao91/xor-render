//! 复用Naga资源维数/类别/权限；只有Python注解与WGSL文本间的最小数据投影。
use super::super::*;
use naga::{ImageClass, ImageDimension, ScalarKind};
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::python::lowering) enum ResourceTy {
    Image {
        dim: ImageDimension,
        arrayed: bool,
        class: ImageClass,
    },
    Sampler {
        comparison: bool,
    },
}
impl ResourceTy {
    pub(in crate::python::lowering) fn wgsl(&self) -> String {
        let Self::Image {
            dim,
            arrayed,
            class,
        } = self
        else {
            return if matches!(self, Self::Sampler { comparison: true }) {
                "sampler_comparison"
            } else {
                "sampler"
            }
            .into();
        };
        if *class == ImageClass::External {
            return "texture_external".into();
        }
        let shape = match dim {
            ImageDimension::D1 => "1d",
            ImageDimension::D2 => "2d",
            ImageDimension::D3 => "3d",
            ImageDimension::Cube => "cube",
        };
        let array = if *arrayed { "_array" } else { "" };
        match class {
            ImageClass::Sampled { kind, multi } => format!(
                "texture_{}{shape}{array}<{}>",
                if *multi { "multisampled_" } else { "" },
                scalar(*kind).wgsl()
            ),
            ImageClass::Depth { multi } => format!(
                "texture_depth_{}{shape}{array}",
                if *multi { "multisampled_" } else { "" }
            ),
            ImageClass::Storage { format, access } => format!(
                "texture_storage_{shape}{array}<{},{}>",
                super::formats::name(*format),
                if access.contains(naga::StorageAccess::STORE) {
                    if access.contains(naga::StorageAccess::LOAD) {
                        "read_write"
                    } else {
                        "write"
                    }
                } else {
                    "read"
                }
            ),
            ImageClass::External => "texture_external".into(),
        }
    }
    pub(in crate::python::lowering) fn texel(&self) -> Ty {
        match self {
            Self::Image {
                class: ImageClass::Depth { .. },
                ..
            } => Ty::Scalar(Scalar::F32),
            Self::Image { class, .. } => Ty::Vector(
                match class {
                    ImageClass::Sampled { kind, .. } => scalar(*kind),
                    ImageClass::Storage { format, .. } => scalar(naga::Scalar::from(*format).kind),
                    _ => Scalar::F32,
                },
                4,
            ),
            Self::Sampler { .. } => Ty::Void,
        }
    }
    pub(in crate::python::lowering) fn coordinate_width(&self) -> usize {
        match self {
            Self::Image {
                dim: ImageDimension::D1,
                ..
            } => 1,
            Self::Image {
                dim: ImageDimension::D2,
                ..
            } => 2,
            _ => 3,
        }
    }
}
fn scalar(kind: ScalarKind) -> Scalar {
    match kind {
        ScalarKind::Sint => Scalar::I32,
        ScalarKind::Uint => Scalar::U32,
        _ => Scalar::F32,
    }
}
