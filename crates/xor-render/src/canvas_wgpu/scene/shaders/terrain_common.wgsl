// 同原LOD224B参数；source/references是logical draw，patch只是冷派生目录。
struct TerrainModel { model: mat4x4<f32>, normal: array<vec4<f32>, 3> }
struct TerrainSource { local_min: vec4<f32>, local_max: vec4<f32>, levels: vec4<u32> }
struct TerrainPatch { source: vec4<u32>, neighbors: vec4<u32>, ranges: vec4<u32>, policy: vec4<f32> }
struct TerrainParams {
    view_projection: mat4x4<f32>, counts: vec4<u32>, levels: array<vec4<u32>, 6>,
    source_counts: vec4<u32>, viewport: vec4<f32>, history: vec4<u32>
}
@group(0) @binding(0) var<storage, read> terrain_models: array<TerrainModel>;
@group(0) @binding(1) var<storage, read> terrain_refs: array<vec4<u32>>;
@group(0) @binding(2) var<storage, read> terrain_metadata: array<ObjectMeta>;
@group(0) @binding(3) var<storage, read> terrain_sources: array<TerrainSource>;
@group(0) @binding(4) var<storage, read> terrain_errors: array<vec4<f32>>;
@group(0) @binding(5) var<storage, read> terrain_patches: array<TerrainPatch>;
@group(0) @binding(6) var<storage, read> terrain_input: array<u32>;
@group(0) @binding(7) var<storage, read_write> terrain_output: array<u32>;
@group(0) @binding(8) var<storage, read_write> terrain_selected: array<u32>;
@group(0) @binding(9) var<uniform> terrain_params: TerrainParams;
fn terrain_index(id: vec3<u32>, groups: vec3<u32>) -> u32 {
    return id.x + id.y * groups.x * 64u;
}
