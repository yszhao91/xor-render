// 固定字宽字段；CPU 保证各记录目标不重叠，尾线程不写，无跨组同步依赖。
@group(0) @binding(0) var<storage, read> patches: array<u32>;
@group(0) @binding(1) var<storage, read_write> destination: array<u32>;

@compute @workgroup_size(64)
fn scatter_updates(@builtin(global_invocation_id) id: vec3<u32>,
    @builtin(num_workgroups) groups: vec3<u32>) {
    let word = id.x + id.y * groups.x * 64u;
    let width = patches[0];
    if word >= width * patches[1] { return; }
    let record = 4u + (word / width) * (width + 1u);
    let component = word % width;
    destination[patches[record] + component] = patches[record + 1u + component];
}
