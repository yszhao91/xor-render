// 只交换已完全分离的可见区间。反向 Z，较大的值靠近相机。
// 区间包含投影矩阵乘加和深度量化余量。近面相交或未知界一律不可交换。
fn order_interval(draw: u32) -> vec2f {
    let b = bounds[references[draw].x];
    if visibility_bound_valid(b) {
        let m = transpose(params.view_projection);
        let c = vec4f(b.center.xyz, 1.0);
        let r = vec4f(b.extent.xyz, 0.0);
        let z = dot(m[2], c);
        let w = dot(m[3], c);
        let dz = dot(abs(m[2]), r) + 0.00001 * (1.0 + dot(abs(m[2]), abs(c) + r));
        let dw = dot(abs(m[3]), r) + 0.00001 * (1.0 + dot(abs(m[3]), abs(c) + r));
        if w > dw && z > dz && z + dz < w - dw && w < 1e30 {
            return vec2f((z-dz)/(w+dw) - 0.000002, (z+dz)/(w-dw) + 0.000002);
        }
    }
    return vec2f(-1.0, 2.0);
}

// 64 个线程各自归约连续段。交换只发生在同一不透明物理批次内部。
// 一条线程负责各段相同偏移上的全部读写，避免原地置换相互覆盖。
var<workgroup> spans: array<vec2f,64>;
fn order_instances(index: u32, lane: u32) {
    let bin = bins[index];
    // 实时压缩计数对整个工作组相同。用统一读取保证所有线程经过相同屏障。
    if lane == 0u {
        sums[0] = global_count(bin.end) - global_count(bin.first);
    }
    let count = workgroupUniformLoad(&sums[0]);
    if count < 128u || count % 4u != 0u { return; }
    let base = params.counts.w + bin.first;
    let width = count / 4u;
    let part = lane / 16u;
    var span = vec2f(2.0, -1.0);
    for (var j=lane%16u; j<width; j+=16u) {
        let d = order_interval(visible[base + part*width + j]);
        span = vec2f(min(span.x,d.x),max(span.y,d.y));
    }
    spans[lane] = span;
    workgroupBarrier();
    for (var step=8u; step>0u; step/=2u) {
        if lane%16u < step {
            let a = spans[lane];
            let b = spans[lane+step];
            spans[lane] = vec2f(min(a.x,b.x), max(a.y,b.y));
        }
        workgroupBarrier();
    }
    if lane == 0u {
        var order = vec4u(0u,1u,2u,3u);
        for (var n=3u; n>0u; n--) {
            for (var k=0u; k<n; k++) {
                let a = order[k];
                let b = order[k+1u];
                if spans[16u*a].y < spans[16u*b].x {
                    order[k] = b;
                    order[k+1u] = a;
                }
            }
        }
        sums[0] = order.x + 4u*order.y + 16u*order.z + 64u*order.w;
    }
    let key = workgroupUniformLoad(&sums[0]);
    if key == 228u { return; }
    // 所有包围盒归约完成之后，才允许写回原来的可见 ID 段。
    storageBarrier();
    for (var i=lane; i<width; i+=64u) {
        let addr = base+i;
        let ids = vec4u(visible[addr], visible[addr+width], visible[addr+2u*width], visible[addr+3u*width]);
        for (var k=0u; k<4u; k++) {
            visible[addr+k*width] = ids[(key>>(2u*k))&3u];
        }
    }
}
