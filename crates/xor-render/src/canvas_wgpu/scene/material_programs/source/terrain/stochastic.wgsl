// 三角格的三个顶点各确定一份源纹理的旋转和平移。相邻三角形共享边顶点，
// 所有材质通道服从同一坐标与权重。uv 以完整源纹理的物理周期为单位。
struct AgTerrainTriangle {
    ids: array<vec2<i32>, 3>,
    weights: vec3<f32>,
}

fn ag_terrain_triangle(uv: vec2<f32>) -> AgTerrainTriangle {
    // 单位边长等边三角格的逆基变换。
    let lattice = vec2<f32>(uv.x - uv.y * 0.57735027, uv.y * 1.15470054);
    let base = vec2<i32>(floor(lattice));
    let f = fract(lattice);
    let flip = f.x + f.y > 1.0;
    let corner = select(base, base + vec2<i32>(1), flip);
    let w = vec3<f32>(abs(1.0 - f.x - f.y), select(f.x, 1.0 - f.y, flip),
        select(f.y, 1.0 - f.x, flip));
    // 收紧重心混合带，减轻颜色及微表面被三份无关样本平均后的对比度损失。
    let w3 = w * w * w;
    return AgTerrainTriangle(array<vec2<i32>, 3>(corner, base + vec2<i32>(1, 0),
        base + vec2<i32>(0, 1)), w3 / dot(w3, vec3<f32>(1.0)));
}

fn ag_terrain_rotate(value: vec2<f32>, quarter_turn: u32) -> vec2<f32> {
    let rotated = select(value, vec2<f32>(-value.y, value.x), (quarter_turn & 1u) != 0u);
    return select(rotated, -rotated, (quarter_turn & 2u) != 0u);
}

// 纹理mip只滤原扫描图。三次重心权重还会在不同的随机样片之间切换。
// 每个格距剩3～12像素时，逐渐把各样片推向该层自己的预滤均值，
// 使窄于一个像素的相位过渡收敛。所有PBR通道共享规则，保持近景原纹素密度。
fn ag_terrain_phase_lod(footprint: f32, texels_per_tile: f32, maximum: f32) -> f32 {
    let source_lod = clamp(log2(max(footprint, 1.0)), 0.0, maximum);
    let tile_fraction = footprint / texels_per_tile;
    let unresolved = smoothstep(1.0/12.0, 1.0/3.0, tile_fraction);
    return mix(source_lod, maximum, unresolved);
}

struct AgTerrainFilter {
    // long_axis 为一像素足迹长轴，单位是源图块周期；footprint 为每次子采样的纹素宽。
    long_axis: vec2<f32>,
    footprint: f32,
    split2: f32,
    split4: f32,
}

fn ag_terrain_filter(dx: vec2<f32>, dy: vec2<f32>, texels_per_tile: f32) -> AgTerrainFilter {
    let lengths = vec2<f32>(dot(dx,dx),dot(dy,dy));
    let raw = sqrt(max(lengths.x,lengths.y));
    let single = AgTerrainFilter(vec2<f32>(0.0),raw,0.0,0.0);
    let trace = lengths.x + lengths.y;
    let area = abs(dx.x * dy.y - dx.y * dy.x);
    // 长短比不超过 4 时保留原取样。完全耗尽的图块即使四分仍只有均值。
    if area >= (4.0/17.0)*trace || raw*1.414214 <= texels_per_tile/64.0 ||
        raw >= texels_per_tile*(4.0/3.0) {
        return single;
    }
    let discriminant = sqrt(max(trace*trace - 4.0*area*area,0.0));
    let major = sqrt(0.5*(trace+discriminant));
    let minor = area/major;
    let aspect = major/max(minor,0.000001);
    let width = major/texels_per_tile;
    let split2 = smoothstep(4.0,8.0,aspect) * smoothstep(1.0/64.0,1.0/24.0,width)
        * (1.0-smoothstep(1.0/12.0,1.0/6.0,minor/texels_per_tile));
    if split2 == 0.0 {
        return single;
    }
    // 只有二分后相位仍开始丢失、且横向有足够分辨率时才继续分为四段。
    let split4 = split2*smoothstep(9.0,16.0,aspect)*smoothstep(1.0/12.0,1.0/5.0,0.5*width);
    let sub_width = max(minor,mix(raw,0.5*major,split2)-0.25*major*split4);
    let diagonal = dx*dx + dy*dy;
    let off_diagonal = 2.0*(dx.x*dx.y+dy.x*dy.y);
    let difference = diagonal.x-diagonal.y;
    // 对称矩阵 JJᵀ 的最大特征向量。沿较大的对角元求解，避开轴对齐时的相消。
    let axis = normalize(select(vec2<f32>(off_diagonal,discriminant-difference),
        vec2<f32>(discriminant+difference,off_diagonal),difference>=0.0));
    return AgTerrainFilter(axis*width,sub_width,split2,split4);
}

struct AgTerrainTap {
    coordinate: vec2<f32>,
    seed: u32,
}

// 同一个相位只求一次随机地址，各纹理仍保留自己的采样器和通道解释。
fn ag_terrain_tap(uv: vec2<f32>, id: vec2<i32>, origin: vec2<f32>, border: f32,
    margin: vec2<f32>) -> AgTerrainTap {
    let cell = bitcast<vec2<u32>>(id);
    return ag_terrain_seeded_tap(uv, ag_terrain_hash(cell.x + ag_terrain_hash(cell.y)), origin, border, margin);
}

fn ag_terrain_seeded_tap(uv: vec2<f32>, seed: u32, origin: vec2<f32>, border: f32,
    margin: vec2<f32>) -> AgTerrainTap {
    return ag_terrain_shifted_tap(uv,seed,ag_terrain_shift(seed),origin,border,margin);
}
fn ag_terrain_shift(seed:u32)->vec2<f32> {
    return vec2<f32>(f32(ag_terrain_hash(seed) >> 8u),
        f32(ag_terrain_hash(seed ^ 0xd1b54a35u) >> 8u)) * (1.0 / 16777216.0);
}
fn ag_terrain_shifted_tap(uv:vec2f,seed:u32,shift:vec2f,origin:vec2f,border:f32,margin:vec2f)->AgTerrainTap {
    let local = fract(ag_terrain_rotate(uv, seed) + shift);
    let coordinate = origin + clamp(vec2<f32>(border) + local * (0.5 - 2.0 * border),
        margin, vec2<f32>(0.5) - margin);
    return AgTerrainTap(coordinate, seed);
}

fn ag_terrain_unrotate_normal(sample: vec4<f32>, seed: u32) -> vec4<f32> {
    let xy = ag_terrain_rotate(sample.xy * 2.0 - 1.0, 0u - seed);
    return vec4<f32>(xy * 0.5 + 0.5, sample.zw);
}

fn ag_terrain_stochastic(tex: texture_2d<f32>, smp: sampler, uv: vec2<f32>,
    origin: vec2<f32>, border: f32, margin: vec2<f32>, lod: f32,
    normal_map: bool) -> vec4<f32> {
    // 最粗安全层每个材质只剩一个 texel。避免给纹理均值附加次像素随机方向。
    if margin.x >= 0.25 {
        if normal_map {
            return vec4<f32>(0.5, 0.5, 1.0, 1.0);
        }
        return textureSampleLevel(tex, smp, origin + vec2<f32>(0.25), lod);
    }
    let tri = ag_terrain_triangle(uv);
    // 固定三角的下标不必动态寻址。先给出三组独立纹理请求，
    // 再按原来的顶点顺序累加，保留每一个旋转种子与权重。
    let a = ag_terrain_tap(uv, tri.ids[0], origin, border, margin);
    let b = ag_terrain_tap(uv, tri.ids[1], origin, border, margin);
    let c = ag_terrain_tap(uv, tri.ids[2], origin, border, margin);
    var first = textureSampleLevel(tex, smp, a.coordinate, lod);
    var second = textureSampleLevel(tex, smp, b.coordinate, lod);
    var third = textureSampleLevel(tex, smp, c.coordinate, lod);
    if normal_map {
        first = ag_terrain_unrotate_normal(first, a.seed);
        second = ag_terrain_unrotate_normal(second, b.seed);
        third = ag_terrain_unrotate_normal(third, c.seed);
    }
    var result = first * tri.weights.x + second * tri.weights.y + third * tri.weights.z;
    if normal_map {
        // 接近安全 mip 尾部时，逐渐滤掉随机方向在单个像素内无法解析的残留倾斜。
        let width = exp2(lod) / f32(textureDimensions(tex).x);
        result = mix(result, vec4<f32>(0.5, 0.5, 1.0, 1.0), smoothstep(0.125, 0.25, width));
    }
    return result;
}

// 点采样、二分和四分的阶段与长轴位置在所有消费路径使用相同定义。
fn ag_terrain_sample_count(shape: AgTerrainFilter, margin: vec2<f32>) -> u32 {
    return select(select(2u,4u,shape.split4>0.0),1u,shape.split2==0.0 || margin.x>=0.25);
}

fn ag_terrain_sample_point(uv: vec2<f32>, shape: AgTerrainFilter, i: u32, count: u32) -> vec2<f32> {
    if count==1u {return uv;}
    let outer = select(-0.25,0.25,(i&1u)!=0u)*shape.split2;
    let inner = select(-0.125,0.125,(i&2u)!=0u)*shape.split4;
    return uv+shape.long_axis*(outer+inner);
}

fn ag_terrain_filtered(tex: texture_2d<f32>, smp: sampler, uv: vec2<f32>,
    origin: vec2<f32>, border: f32, margin: vec2<f32>, lod: f32, normal_map: bool,
    shape: AgTerrainFilter) -> vec4<f32> {
    let count = ag_terrain_sample_count(shape,margin);
    if count == 1u {
        return ag_terrain_stochastic(tex,smp,uv,origin,border,margin,lod,normal_map);
    }
    // 一至二、二至四的过渡从重叠样点展开，不切换权重；每个子足迹独立定位三角格。
    var total = vec4<f32>(0.0);
    for (var i=0u; i<count; i++) {
        total += ag_terrain_stochastic(tex,smp,ag_terrain_sample_point(uv,shape,i,count),
            origin,border,margin,lod,normal_map);
    }
    return total/f32(count);
}

// 原尺度切线细节被像素足迹滤掉后，取同一层八倍周期的中尺度起伏。
// 次级足迹按最长轴保守选层，继续使用同一图集边界和随机旋转的逆变换。
fn ag_terrain_meso(tex:texture_2d<f32>,smp:sampler,uv:vec2<f32>,origin:vec2<f32>,
    border:f32,dimensions:vec2<f32>,span:f32,major:f32,maximum:f32,fine:vec3<f32>)->vec3<f32> {
    let blend=0.42*smoothstep(6.0,42.0,major)*(1.0-smoothstep(0.45,2.0,major/(dimensions.x*span)));
    if blend<=0.0 {return fine;}
    let lod=ag_terrain_phase_lod(major*0.125,dimensions.x*span,maximum);
    let margin=vec2<f32>(0.5*exp2(min(lod+1.0,maximum)))/dimensions;
    let meso=ag_terrain_stochastic(tex,smp,uv*0.125,origin,border,margin,lod,true).xyz;
    return mix(fine,meso,blend);
}
