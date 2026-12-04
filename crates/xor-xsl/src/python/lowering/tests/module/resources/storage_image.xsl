from xsl import resource, storage, compute, u32, uvec3, uvec4, ivec2, builtin
image: texture_2d[u32] = resource(group=0, binding=0)
output_image: texture_storage_2d["rgba32uint", "write"] = resource(group=0, binding=1)
@compute(workgroup_size=(4, 1, 1))
def transform(index: builtin[uvec3, "global_invocation_id"]) -> None:
    dimensions = texture_dimensions(image)
    if index.x < dimensions.x and index.y < dimensions.y:
        value = texture_load(image, ivec2(index.xy), 0)
        texture_store(output_image, ivec2(index.xy), value + uvec4(3, 5, 7, 11))
