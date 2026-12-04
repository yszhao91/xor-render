width: u32 = override(id=7)
fixed_count = u32(1) + u32(3)
scratch: array[u32, (width * u32(2))] = workgroup()
offsets: array[u32, fixed_count] = private()
output_words: array[u32] = storage(group=0, binding=0, access="read_write")

@compute(workgroup_size=(4, 1, 1))
def main(lane: builtin[u32, "local_invocation_index"]) -> None:
    offsets[lane] = lane * u32(2) + u32(3)
    scratch[lane] = offsets[lane]
    workgroup_barrier()
    output_words[lane] = scratch[u32(3) - lane] + u32(len(offsets))
