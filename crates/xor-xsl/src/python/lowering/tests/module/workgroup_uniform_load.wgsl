@id(7) override seed: u32;
var<workgroup> pairs: array<vec2<u32>, 2>;
var<workgroup> counter: atomic<u32>;
@group(0) @binding(0) var<storage, read_write> output_words: array<u32>;

@compute @workgroup_size(4, 1, 1)
fn main(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    if lane == 0u {
        pairs[0u] = vec2<u32>(seed + group.x * 32u, 11u);
        atomicStore(&counter, seed + group.x * 64u);
    }
    let pair = workgroupUniformLoad(&pairs[0u]);
    let tally = workgroupUniformLoad(&counter);
    if pair.y == 11u {
        workgroupBarrier();
    }
    let base = (group.x * 4u + lane) * 2u;
    output_words[base] = pair.x + pair.y;
    output_words[base + 1u] = tally + lane;
}
