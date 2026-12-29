// 片元只读，格点坐标无量纲。驻留区外仍执行同一随机投影，边界不能 wrap。
@group(2) @binding(15) var<storage,read> ag_grid:array<vec2u>;
fn ag_resident_tap(uv:vec2f,id:vec2i,origin:vec2f,border:f32,margin:vec2f)->AgTerrainTap {
    let xy=bitcast<vec2u>(id)+vec2u(2048,1024);
    if all(xy<vec2u(4096,2048)) {
        let pair=ag_grid[xy.x+xy.y*4096u];
        let shift=vec2f(pair&vec2u(0xffffffu))*(1.0/16777216.0);
        return ag_terrain_shifted_tap(uv,pair.x>>24u,shift,origin,border,margin);
    }
    return ag_terrain_tap(uv,id,origin,border,margin);
}
