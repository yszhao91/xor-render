fn tint(word: u32) -> vec4f {
    if word % 2u == 0u {
        return vec4f(1.0, 0.0, 0.0, 1.0);
    }
    return vec4f(0.0, 1.0, 0.0, 1.0);
}
