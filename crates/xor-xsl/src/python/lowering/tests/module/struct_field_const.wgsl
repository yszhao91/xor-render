const BASE = 2u;
const WIDTH = BASE + 1u;

struct Row {
    values: array<u32, WIDTH>,
}

@group(0) @binding(0) var<storage, read> input_row: Row;
@group(0) @binding(1) var<storage, read_write> output_words: array<u32>;

@compute @workgroup_size(1, 1, 1)
fn main() {
    output_words[0] = input_row.values[0] + input_row.values[1] + input_row.values[2] + WIDTH;
}
