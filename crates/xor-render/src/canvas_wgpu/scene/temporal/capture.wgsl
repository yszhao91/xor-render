// GPU只捕获当前真实source四表和actual LOD；不持CPU N个模型镜像或回读。
struct CaptureModel { model: mat4x4<f32>, normal: array<vec4<f32>, 3> }
struct PreviousMotionSource { model: mat4x4<f32>, identity: vec4<u32>, lod_levels: array<u32,16> }
struct CaptureParams { counts: vec4<u32> }
@group(0) @binding(0) var<storage,read> models: array<CaptureModel>;
@group(0) @binding(1) var<storage,read> references: array<vec4<u32>>;
@group(0) @binding(2) var<storage,read> metadata: array<ObjectMeta>;
@group(0) @binding(3) var<storage,read> selected: array<u32>;
@group(0) @binding(4) var<storage,read_write> destination: array<PreviousMotionSource>;
@group(0) @binding(5) var<uniform> params: CaptureParams;

fn capture_model_finite(model:mat4x4<f32>)->bool {
    for(var column=0u;column<4u;column+=1u) {
        let bits=bitcast<vec4<u32>>(model[column]);
        if any((bits & vec4<u32>(0x7f800000u))==vec4<u32>(0x7f800000u)) {return false;}
    }
    return true;
}
@compute @workgroup_size(64)
fn capture_sources(@builtin(global_invocation_id) id:vec3<u32>,@builtin(num_workgroups) groups:vec3<u32>) {
    let draw=id.x+id.y*groups.x*64u;
    if draw>=params.counts.x || draw>=arrayLength(&destination) {return;}
    var row:PreviousMotionSource;
    row.model=mat4x4<f32>(vec4<f32>(0.0),vec4<f32>(0.0),vec4<f32>(0.0),vec4<f32>(0.0));
    row.identity=vec4<u32>(0u);
    for(var view=0u;view<16u;view+=1u) {row.lod_levels[view]=0u;}
    if draw<arrayLength(&references) {
        let reference=references[draw];
        if reference.x<arrayLength(&models) && reference.x<arrayLength(&metadata) {
            let model=models[reference.x].model;
            if object_meta_valid(metadata[reference.x],reference) && capture_model_finite(model) {
                row.model=model;
                row.identity=vec4<u32>(reference.xyz,1u);
                for(var view=0u;view<16u;view+=1u) {
                    if (params.counts.z & (1u<<view))!=0u && draw<params.counts.y {
                        let index=view*params.counts.y+draw;
                        if index<arrayLength(&selected) {row.lod_levels[view]=selected[index];}
                        else {row.identity.w=0u;}
                    }
                }
            }
        }
    }
    destination[draw]=row;
}
