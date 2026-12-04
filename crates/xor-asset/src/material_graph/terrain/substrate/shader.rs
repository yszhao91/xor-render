//! 只产生无绑定的规则函数；固定阈值与hash参数借同一语义Owner，不依赖Editor。
use super::*;
pub fn terrain_substrate_shader_library() -> String {
    // WGSL const不允许bitcast；Rust最短round-trip十进制配显式f32类型，保原f32位型。
    let scalar = |v: f32| format!("{v:?}");
    let mut source = format!(
        "const AG_SOIL_LO:f32={};const AG_SOIL_HI:f32={};const AG_NOISE_COARSE:f32={};const AG_NOISE_DETAIL:f32={};const AG_DETAIL_SCALE:f32={};const AG_DETAIL_OFFSET:f32={};\nconst AG_HASH_MUL={}u;const AG_HASH_ADD={}u;const AG_HASH_WORD={}u;\n",
        scalar(SOIL_RANGE[0]),
        scalar(SOIL_RANGE[1]),
        scalar(NOISE_BLEND[0]),
        scalar(NOISE_BLEND[1]),
        scalar(DETAIL_SCALE),
        scalar(DETAIL_OFFSET),
        HASH_STATE[0],
        HASH_STATE[1],
        HASH_WORD
    );
    source.push_str(include_str!("kernel.wgsl"));
    source
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generated_typed_const_literals_roundtrip_exact_original_f32_bits() {
        let source = terrain_substrate_shader_library();
        for (name, value) in [
            ("AG_SOIL_LO", SOIL_RANGE[0]),
            ("AG_SOIL_HI", SOIL_RANGE[1]),
            ("AG_NOISE_COARSE", NOISE_BLEND[0]),
            ("AG_NOISE_DETAIL", NOISE_BLEND[1]),
            ("AG_DETAIL_SCALE", DETAIL_SCALE),
            ("AG_DETAIL_OFFSET", DETAIL_OFFSET),
        ] {
            let prefix = format!("const {name}:f32=");
            let literal = source
                .split(&prefix)
                .nth(1)
                .unwrap()
                .split(';')
                .next()
                .unwrap();
            assert_eq!(literal.parse::<f32>().unwrap().to_bits(), value.to_bits());
        }
        assert!(!source.contains("=bitcast<f32>"));
    }
}
