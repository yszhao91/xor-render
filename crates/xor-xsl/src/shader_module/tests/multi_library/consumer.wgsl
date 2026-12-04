fn import_a(value: u32) -> u32 {
    return value + 9001u;
}

fn import_b(value: u32) -> u32 {
    return value + 9002u;
}

fn import_extra(value: u32) -> u32 {
    return value + 9003u;
}

@group(0) @binding(0) var<storage, read_write> output_words: array<u32>;

@compute @workgroup_size(1, 1, 1)
fn main() {
    let seed = output_words[0];
    output_words[0] = import_a(seed);
    output_words[1] = import_b(seed);
    output_words[2] = import_extra(seed);
}
