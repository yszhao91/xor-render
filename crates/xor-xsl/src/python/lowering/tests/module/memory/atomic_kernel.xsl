from xsl import array, u32, uvec3, atomic, storage, private, ptr, compute, builtin
scratch: u32 = private(u32(0))
counters: array[atomic[u32], 19] = storage(group=0, binding=0, access="read_write")
results: array[u32] = storage(group=0, binding=1, access="read_write")
def change_local(value: ptr["function", u32]) -> None:
    store(value, load(value) + u32(3))
def change_private(value: ptr["private", u32]) -> None:
    store(value, load(value) + u32(5))
@compute(workgroup_size=(8, 1, 1))
def main(index: builtin[uvec3, "global_invocation_id"]) -> None:
    global scratch
    if index.x < u32(19):
        value = index.x
        change_local(address_of(value))
        scratch = value
        change_private(address_of(scratch))
        atomic_store(address_of(counters[index.x]), scratch)
        before = atomic_add(address_of(counters[index.x]), u32(2))
        compared = atomic_compare_exchange_weak(address_of(counters[index.x]), scratch + u32(2), scratch + u32(4))
        results[index.x * u32(4)] = before
        results[index.x * u32(4) + u32(1)] = compared.old_value
        results[index.x * u32(4) + u32(2)] = u32(compared.exchanged)
        results[index.x * u32(4) + u32(3)] = atomic_load(address_of(counters[index.x]))
