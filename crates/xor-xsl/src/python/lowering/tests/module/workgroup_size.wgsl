@id(7) override width: u32;
const factor = 2u;
@group(0) @binding(0) var<storage, read_write> output_words: array<u32>;

@compute @workgroup_size(width * factor, 1u + 1u, 1u)
fn main(@builtin(local_invocation_id) loc: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    output_words[lane] = 100u * loc.y + loc.x;
}

@compute @workgroup_size(1, 1, 1)
fn independent() {
    output_words[0u] = 77u;
}
