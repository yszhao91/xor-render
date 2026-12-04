const BIAS = 7u;

fn helper(value: u32) -> u32 {
    return value * 3u;
}

fn adjust(value: u32) -> u32 {
    return helper(value) + BIAS;
}

fn extra(value: u32) -> u32 {
    return helper(value) + 2u * BIAS;
}
