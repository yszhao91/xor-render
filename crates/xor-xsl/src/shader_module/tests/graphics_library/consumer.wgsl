struct Interstage {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) seed: u32,
}

fn imported(word: u32) -> vec4f {
    return vec4f(0.0, 0.0, f32(word & 1u), 1.0);
}

@vertex
fn vs9_(@builtin(vertex_index) index: u32) -> Interstage {
    let p = array<vec2f, 3>(vec2f(-1.0, -1.0), vec2f(3.0, -1.0), vec2f(-1.0, 3.0));
    return Interstage(vec4f(p[index], 0.0, 1.0), 11u);
}

@fragment
fn fs7_(value: Interstage) -> @location(0) vec4f {
    let pix = vec2u(value.position.xy);
    return imported(value.seed + pix.x + pix.y);
}
