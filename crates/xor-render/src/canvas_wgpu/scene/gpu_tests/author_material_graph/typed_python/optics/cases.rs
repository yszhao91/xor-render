//! 有限作者输入与独立预期；invalid掩码由夹具明确指定，不复用生产域检查。
use super::*;
#[derive(Clone, Copy, Debug)]
pub(super) struct Values {
    pub factor: f32,
    pub color: [f32; 3],
    pub ior: f32,
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Case {
    pub mask: u8,
    pub valid: u8,
    pub raw: usize,
    pub language: usize,
    pub values: Values,
    pub raw_read: bool,
}
pub(super) const OUTPUT: Values = Values {
    factor: 0.25,
    color: [2.0, 0.25, 1.0],
    ior: 1.33,
};
pub(super) fn raw_surface(raw: usize) -> RenderMaterialSurface {
    RenderMaterialSurface {
        base_color: [0.25, 0.5, 0.75, 1.0],
        metallic: 0.35,
        roughness: 0.55,
        specular: (raw != 0).then_some(xor_asset::SpecularParameters {
            factor: 0.75,
            color: [0.5, 1.5, 0.25],
        }),
        ior: (raw != 0).then_some(1.8),
        ..Default::default()
    }
}
pub(super) fn expected(case: Case) -> RenderMaterialSurface {
    let mut result = raw_surface(case.raw);
    if case.raw == 0 && case.valid == 0 {
        return result;
    }
    // 双贴图为Data.A=64/255、线性Color=[0,1,1]，只手算一次合成。
    let mut original = if case.raw == 0 {
        Values {
            factor: 1.0,
            color: [1.0; 3],
            ior: 1.5,
        }
    } else {
        Values {
            factor: 0.75,
            color: [0.5, 1.5, 0.25],
            ior: 1.8,
        }
    };
    if case.raw == 2 {
        original.factor *= 64.0 / 255.0;
        original.color[0] = 0.0;
    }
    result.specular = Some(xor_asset::SpecularParameters {
        factor: if case.valid & 1 != 0 {
            case.values.factor
        } else {
            original.factor
        },
        color: if case.valid & 2 != 0 {
            case.values.color
        } else {
            original.color
        },
    });
    result.ior = Some(if case.valid & 4 != 0 {
        case.values.ior
    } else {
        original.ior
    });
    result
}
pub(super) fn matrix() -> Vec<Case> {
    (0..3)
        .flat_map(|raw| {
            (0..8).map(move |mask| Case {
                mask,
                valid: mask,
                raw,
                language: (usize::from(mask) + raw) % 3,
                values: OUTPUT,
                raw_read: false,
            })
        })
        .collect()
}
pub(super) fn boundaries() -> Vec<Case> {
    let data = [
        (
            7,
            2,
            Values {
                factor: 0.0,
                color: [16.0, 0.5, 0.0],
                ior: 0.0,
            },
        ),
        (
            7,
            1,
            Values {
                factor: 1.0,
                color: [0.0, 2.0, 8.0],
                ior: 1.0,
            },
        ),
        (7, 0, OUTPUT),
        (
            7,
            2,
            Values {
                ior: f32::MAX,
                ..OUTPUT
            },
        ),
        (
            6,
            2,
            Values {
                factor: -0.5,
                ..OUTPUT
            },
        ),
        (
            5,
            2,
            Values {
                color: [-1.0, 2.0, 1.0],
                ..OUTPUT
            },
        ),
        (3, 2, Values { ior: 0.5, ..OUTPUT }),
        (
            0,
            0,
            Values {
                factor: -0.5,
                color: [-1.0, 2.0, 1.0],
                ior: 0.5,
            },
        ),
        (
            6,
            1,
            Values {
                factor: 1.5,
                ..OUTPUT
            },
        ),
        // 单独正factor+IOR0，避免factor0把IOR的Fresnel差异完全掩盖。
        (
            7,
            1,
            Values {
                factor: 0.5,
                color: [2.0, 0.5, 1.0],
                ior: 0.0,
            },
        ),
    ];
    data.into_iter()
        .enumerate()
        .map(|(i, (valid, raw, values))| Case {
            mask: 7,
            valid,
            raw,
            language: i % 3,
            values,
            raw_read: false,
        })
        .chain((0..3).map(|language| Case {
            mask: 7,
            valid: 7,
            raw: 2,
            language,
            raw_read: true,
            values: Values {
                factor: 0.75,
                color: [0.5, 1.5, 0.25],
                ior: 1.8,
            },
        }))
        .collect()
}
