seed: u32 = override(id=7)
pairs: array[uvec2, 2] = workgroup()
counter: atomic[u32] = workgroup()
output_words: array[u32] = storage(group=0, binding=0, access="read_write")

@compute(workgroup_size=(4, 1, 1))
def main(group: builtin[uvec3, "workgroup_id"], lane: builtin[u32, "local_invocation_index"]) -> None:
    if lane == u32(0):
        pairs[0] = uvec2(seed + group.x * u32(32), u32(11))
        atomic_store(address_of(counter), seed + group.x * u32(64))
    pair = workgroup_uniform_load(address_of(pairs[0]))
    tally = workgroup_uniform_load(address_of(counter))
    if pair.y == u32(11):
        workgroup_barrier()
    base = (group.x * u32(4) + lane) * u32(2)
    output_words[base] = pair.x + pair.y
    output_words[base + u32(1)] = tally + lane
