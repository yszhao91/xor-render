@id(7) override width: u32;
const fixed_count = 1u + 3u;
var<workgroup> scratch: array<u32, (width * 2u)>;
var<private> offsets: array<u32, fixed_count>;
@group(0) @binding(0) var<storage, read_write> output_words: array<u32>;

@compute @workgroup_size(4, 1, 1)
fn main(@builtin(local_invocation_index) lane: u32) {
    offsets[lane] = lane * 2u + 3u;
    scratch[lane] = offsets[lane];
    workgroupBarrier();
    output_words[lane] = scratch[3u - lane] + fixed_count;
}
