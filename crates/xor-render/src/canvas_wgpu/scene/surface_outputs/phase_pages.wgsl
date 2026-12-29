// 8×8 格一页，页标签从零单向变更。槽冲突时直接算原值，不替换正在读取的格点。
// 每个分量单独携带就绪位，两个写入者永远计算同一格的相同整数，不依赖跨地址的内存顺序。
struct AgLatticePage {
    tag: atomic<u32>,
    cells: array<atomic<u32>,128>,
}
@group(2) @binding(15) var<storage,read_write> ag_grid:array<AgLatticePage>;

fn ag_resident_tap(uv:vec2f,id:vec2i,origin:vec2f,border:f32,margin:vec2f)->AgTerrainTap {
    let page = id >> vec2u(3u);
    if all(page>=vec2i(-32767)) && all(page<=vec2i(32767)) {
        let key = vec2u(page + vec2i(32768));
        let tag = key.x | (key.y << 16u);
        let slot = ag_terrain_hash(tag) & 4095u;
        var owner = atomicLoad(&ag_grid[slot].tag);
        if owner==0u {
            let claim = atomicCompareExchangeWeak(&ag_grid[slot].tag,0u,tag);
            owner = select(claim.old_value,tag,claim.exchanged);
        }
        if owner==tag {
            let xy = bitcast<vec2u>(id)&vec2u(7u);
            let index = 2u*(xy.x+xy.y*8u);
            let a = atomicLoad(&ag_grid[slot].cells[index]);
            let b = atomicLoad(&ag_grid[slot].cells[index+1u]);
            if (a & b & 0x80000000u)!=0u {
                let shift = vec2f(vec2u(a,b)&vec2u(0xffffffu))*(1.0/16777216.0);
                return ag_terrain_shifted_tap(uv,(a>>24u)&3u,shift,origin,border,margin);
            }
            let cell = bitcast<vec2u>(id);
            let seed = ag_terrain_hash(cell.x + ag_terrain_hash(cell.y));
            let shift = ag_terrain_shift(seed);
            let bits = vec2u(shift*16777216.0);
            atomicStore(&ag_grid[slot].cells[index],0x80000000u|((seed&3u)<<24u)|bits.x);
            atomicStore(&ag_grid[slot].cells[index+1u],0x80000000u|bits.y);
            return ag_terrain_shifted_tap(uv,seed,shift,origin,border,margin);
        }
    }
    return ag_terrain_tap(uv,id,origin,border,margin);
}
