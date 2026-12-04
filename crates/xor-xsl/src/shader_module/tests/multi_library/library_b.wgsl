const BIAS = 2u;

fn helper(value: u32) -> u32 {
    return value * 5u;
}

fn adjust(value: u32) -> u32 {
    return helper(value) + BIAS;
}
