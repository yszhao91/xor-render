@group(0) @binding(0) var image: texture_2d<u32>;
@group(0) @binding(1) var output_image: texture_storage_2d<rgba32uint,write>;
@compute @workgroup_size(4,1,1)
fn native_transform(@builtin(global_invocation_id) index: vec3<u32>) {
    let size = textureDimensions(image);
    if index.x < size.x && index.y < size.y {
        let source = textureLoad(image,vec2<i32>(index.xy),0);
        textureStore(output_image,vec2<i32>(index.xy),source+vec4<u32>(3u,5u,7u,11u));
    }
}
