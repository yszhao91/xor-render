width: u32 = override(id=7)
factor = u32(2)
output_words: array[u32] = storage(group=0, binding=0, access="read_write")

@compute(workgroup_size=(width * factor, u32(1) + u32(1), 1))
def main(local: builtin[uvec3, "local_invocation_id"], lane: builtin[u32, "local_invocation_index"]) -> None:
    output_words[lane] = u32(100) * local.y + local.x

@compute(workgroup_size=(1, 1, 1))
def independent() -> None:
    output_words[0] = u32(77)
