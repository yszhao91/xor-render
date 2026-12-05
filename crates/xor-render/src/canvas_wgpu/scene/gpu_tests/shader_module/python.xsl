from xsl import u32, uvec3, array, uniform, storage, workgroup, override
from xsl import compute, builtin, workgroup_barrier
class Settings:
    count: u32
    bias: u32
    padding0: u32
    padding1: u32
settings: Settings = uniform(group=0, binding=0)
source: array[u32] = storage(group=0, binding=1, access="read")
destination: array[u32] = storage(group=0, binding=2, access="read_write")
tile: array[u32, 8] = workgroup()
GAIN: u32 = override(3, id=7)
@compute(workgroup_size=(8, 1, 1))
def reverse_words(gid: builtin[uvec3, "global_invocation_id"], lane: builtin[u32, "local_invocation_index"]) -> None:
    value = u32(0)
    if gid.x < settings.count:
        value = source[gid.x]
    tile[lane] = value
    workgroup_barrier()
    if gid.x < settings.count:
        destination[gid.x] = tile[u32(7) - lane] * GAIN + settings.bias
