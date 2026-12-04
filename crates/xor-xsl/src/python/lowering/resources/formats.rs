//! 格式只从真实Naga枚举投影；能力与format/access设备组合由共同核/Host准入。
use naga::StorageFormat;
const FORMATS: &[(&str, StorageFormat)] = &[
    ("r8unorm", StorageFormat::R8Unorm),
    ("r8snorm", StorageFormat::R8Snorm),
    ("r8uint", StorageFormat::R8Uint),
    ("r8sint", StorageFormat::R8Sint),
    ("r16uint", StorageFormat::R16Uint),
    ("r16sint", StorageFormat::R16Sint),
    ("r16float", StorageFormat::R16Float),
    ("rg8unorm", StorageFormat::Rg8Unorm),
    ("rg8snorm", StorageFormat::Rg8Snorm),
    ("rg8uint", StorageFormat::Rg8Uint),
    ("rg8sint", StorageFormat::Rg8Sint),
    ("r32uint", StorageFormat::R32Uint),
    ("r32sint", StorageFormat::R32Sint),
    ("r32float", StorageFormat::R32Float),
    ("rg16uint", StorageFormat::Rg16Uint),
    ("rg16sint", StorageFormat::Rg16Sint),
    ("rg16float", StorageFormat::Rg16Float),
    ("rgba8unorm", StorageFormat::Rgba8Unorm),
    ("rgba8snorm", StorageFormat::Rgba8Snorm),
    ("rgba8uint", StorageFormat::Rgba8Uint),
    ("rgba8sint", StorageFormat::Rgba8Sint),
    ("bgra8unorm", StorageFormat::Bgra8Unorm),
    ("rgb10a2uint", StorageFormat::Rgb10a2Uint),
    ("rgb10a2unorm", StorageFormat::Rgb10a2Unorm),
    ("rg11b10ufloat", StorageFormat::Rg11b10Ufloat),
    ("rg32uint", StorageFormat::Rg32Uint),
    ("rg32sint", StorageFormat::Rg32Sint),
    ("rg32float", StorageFormat::Rg32Float),
    ("rgba16uint", StorageFormat::Rgba16Uint),
    ("rgba16sint", StorageFormat::Rgba16Sint),
    ("rgba16float", StorageFormat::Rgba16Float),
    ("rgba32uint", StorageFormat::Rgba32Uint),
    ("rgba32sint", StorageFormat::Rgba32Sint),
    ("rgba32float", StorageFormat::Rgba32Float),
    ("r16unorm", StorageFormat::R16Unorm),
    ("r16snorm", StorageFormat::R16Snorm),
    ("rg16unorm", StorageFormat::Rg16Unorm),
    ("rg16snorm", StorageFormat::Rg16Snorm),
    ("rgba16unorm", StorageFormat::Rgba16Unorm),
    ("rgba16snorm", StorageFormat::Rgba16Snorm),
];
pub(super) fn parse(name: &str) -> Option<StorageFormat> {
    FORMATS.iter().find(|(n, _)| *n == name).map(|(_, f)| *f)
}
pub(super) fn name(format: StorageFormat) -> &'static str {
    FORMATS
        .iter()
        .find(|(_, f)| *f == format)
        .map_or("unsupported_format", |(name, _)| name)
}

#[cfg(test)]
pub(in crate::python::lowering) fn entries() -> &'static [(&'static str, StorageFormat)] {
    FORMATS
}
