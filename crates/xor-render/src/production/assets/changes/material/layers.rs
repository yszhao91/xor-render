//! 参数DTO没有位键，冷描述Owner按原字段穷尽投影；以后新增字段必须显式接入。
use xor_asset::{
    AnisotropyParameterOverrides, AnisotropyParameters, ClearcoatParameterOverrides,
    ClearcoatParameters, SheenParameterOverrides, SheenParameters, SpecularParameterOverrides,
    SpecularParameters, TransmissionParameterOverrides, TransmissionParameters,
    VolumeAttenuationDistance, VolumeParameterOverrides, VolumeParameters,
};

pub(super) fn clearcoat(value: ClearcoatParameters) -> [u32; 3] {
    let ClearcoatParameters {
        factor,
        roughness,
        normal_scale,
    } = value;
    [factor, roughness, normal_scale].map(f32::to_bits)
}
pub(super) fn clearcoat_override(value: ClearcoatParameterOverrides) -> [Option<u32>; 3] {
    let ClearcoatParameterOverrides {
        factor,
        roughness,
        normal_scale,
    } = value;
    [factor, roughness, normal_scale].map(|v| v.map(f32::to_bits))
}
pub(super) fn specular(value: SpecularParameters) -> (u32, [u32; 3]) {
    let SpecularParameters { factor, color } = value;
    (factor.to_bits(), color.map(f32::to_bits))
}
pub(super) fn specular_override(
    value: SpecularParameterOverrides,
) -> (Option<u32>, Option<[u32; 3]>) {
    let SpecularParameterOverrides { factor, color } = value;
    (factor.map(f32::to_bits), color.map(|v| v.map(f32::to_bits)))
}
pub(super) fn transmission(value: TransmissionParameters) -> u32 {
    let TransmissionParameters { factor } = value;
    factor.to_bits()
}
pub(super) fn transmission_override(value: TransmissionParameterOverrides) -> Option<u32> {
    let TransmissionParameterOverrides { factor } = value;
    factor.map(f32::to_bits)
}

// None是Infinite；Some保留Finite的全部位。外层作者Option仍由调用方单独保留。
fn distance(value: VolumeAttenuationDistance) -> Option<u32> {
    match value {
        VolumeAttenuationDistance::Infinite => None,
        VolumeAttenuationDistance::Finite(distance) => Some(distance.to_bits()),
    }
}
pub(super) fn volume(value: VolumeParameters) -> (u32, Option<u32>, [u32; 3]) {
    let VolumeParameters {
        thickness,
        attenuation_distance,
        attenuation_color,
    } = value;
    (
        thickness.to_bits(),
        distance(attenuation_distance),
        attenuation_color.map(f32::to_bits),
    )
}
pub(super) fn volume_override(
    value: VolumeParameterOverrides,
) -> (Option<u32>, Option<Option<u32>>, Option<[u32; 3]>) {
    let VolumeParameterOverrides {
        thickness,
        attenuation_distance,
        attenuation_color,
    } = value;
    (
        thickness.map(f32::to_bits),
        attenuation_distance.map(distance),
        attenuation_color.map(|v| v.map(f32::to_bits)),
    )
}
pub(super) fn anisotropy(value: AnisotropyParameters) -> [u32; 2] {
    let AnisotropyParameters { strength, rotation } = value;
    [strength, rotation].map(f32::to_bits)
}
pub(super) fn anisotropy_override(value: AnisotropyParameterOverrides) -> [Option<u32>; 2] {
    let AnisotropyParameterOverrides { strength, rotation } = value;
    [strength, rotation].map(|v| v.map(f32::to_bits))
}
pub(super) fn sheen(value: SheenParameters) -> ([u32; 3], u32) {
    let SheenParameters { color, roughness } = value;
    (color.map(f32::to_bits), roughness.to_bits())
}
pub(super) fn sheen_override(value: SheenParameterOverrides) -> (Option<[u32; 3]>, Option<u32>) {
    let SheenParameterOverrides { color, roughness } = value;
    (
        color.map(|v| v.map(f32::to_bits)),
        roughness.map(f32::to_bits),
    )
}
