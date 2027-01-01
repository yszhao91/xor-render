//! 在同一活跃层和投影轴内即时采样所需槽。寄存状态为当前子足迹的通道和，不跨层缓存。
use super::{
    sampling,
    terrain_layers::{PROJECTIONS, STOCHASTIC_AXES},
};
use std::fmt::Write;

pub(super) fn function(mask: u8) -> String {
    generate(mask, super::terrain_schedule::projection())
}

fn generate(mask: u8, plan: super::terrain_schedule::Projection) -> String {
    let slots: Vec<_> = (0..3).filter(|s| mask & (1 << s) != 0).collect();
    let ty = format!("AgTerrainGroup{mask}");
    let mut code = format!("struct {ty} {{\n");
    for slot in &slots {
        let width = if mask & 8 != 0 && *slot == 2 { 4 } else { 3 };
        writeln!(code, "s{slot}: vec{width}<f32>,").unwrap();
    }
    code.push_str("}\n");
    let cached = super::terrain_schedule::phase_cache(&mut code, mask);
    taps(&mut code, &slots, &ty, mask, cached, plan);
    filter(&mut code, &slots, &ty, mask, cached);
    layer(&mut code, &slots, &ty, mask);
    if mask & 8 == 0 {
        compose(&mut code, &slots, &ty, mask);
    } else {
        super::height_group::compose(&mut code, &slots, &ty, mask, plan.equal_maps);
    }
    code
}

/// 三角格、随机种子和最终 atlas 坐标只求一次；颜色、法线和 ARM 各自读取原纹理/采样器。
fn taps(
    code: &mut String,
    slots: &[u32],
    ty: &str,
    mask: u8,
    cached: bool,
    plan: super::terrain_schedule::Projection,
) {
    let state = if cached {
        format!(",cache:ptr<function,AgPhase{mask}>")
    } else {
        String::new()
    };
    writeln!(code, "fn ag_group_sample_{mask}(uv:vec2<f32>,origin:vec2<f32>,border:f32,margin:vec2<f32>,lod:f32,width:f32,enabled:u32{state})->{ty} {{ var r:{ty};").unwrap();
    let suffix = |slot| {
        if slot == 2 && mask & 8 != 0 {
            ""
        } else {
            ".rgb"
        }
    };
    code.push_str("if margin.x >= 0.25 {\n");
    for &slot in slots {
        let (_, tex, smp, _) = sampling::slot_info(slot);
        if slot == 1 {
            code.push_str("r.s1=vec3<f32>(0.5,0.5,1.0);\n");
        } else {
            writeln!(
                code,
                "if (enabled & (1u<<{slot}u))!=0u {{r.s{slot}=textureSampleLevel({tex},{smp},origin+vec2<f32>(0.25),lod){};}}",suffix(slot)
            )
            .unwrap();
        }
    }
    // 与单槽路径一致，显式给出三个地址，避免动态索引和逐顶点重复分支。
    code.push_str("return r; }\nlet tri=ag_terrain_triangle(uv);\n");
    if plan.rows {
        // 三角格只含两行。复用行哈希不要求更改纹理请求顺序。
        super::terrain_schedule::taps(code, cached);
    } else {
        for i in 0..3 {
            writeln!(
                code,
                "let tap{i}=ag_terrain_tap(uv,tri.ids[{i}],origin,border,margin);"
            )
            .unwrap();
        }
    }
    let order = if plan.normal_first {
        [1, 0, 2]
    } else {
        [0, 1, 2]
    };
    for slot in order.into_iter().filter(|s| slots.contains(s)) {
        let (_, tex, smp, _) = sampling::slot_info(slot);
        writeln!(code, "if (enabled & (1u<<{slot}u))!=0u {{").unwrap();
        for i in 0..3 {
            let sample = format!("textureSampleLevel({tex},{smp},tap{i}.coordinate,lod)");
            let sample = if slot == 1 {
                format!("ag_terrain_unrotate_normal({sample},tap{i}.seed)")
            } else {
                sample
            };
            writeln!(
                code,
                "r.s{slot}+={sample}{}*tri.weights[{i}];",
                suffix(slot)
            )
            .unwrap();
        }
        code.push_str("}\n");
    }
    if slots.contains(&1) {
        code.push_str(
            "r.s1=mix(r.s1,vec3<f32>(0.5,0.5,1.0),smoothstep(0.125,0.25,exp2(lod)/width));\n",
        );
    }
    code.push_str("return r; }\n");
}

fn filter(code: &mut String, slots: &[u32], ty: &str, mask: u8, cached: bool) {
    writeln!(code, "fn ag_group_filter_{mask}(uv:vec2<f32>,gx:vec2<f32>,gy:vec2<f32>,origin:vec2<f32>,border:f32,dim:vec2<f32>,maximum:f32,enabled:u32)->{ty} {{").unwrap();
    code.push_str("let span=0.5-2.0*border;let shape=ag_terrain_filter(gx*dim,gy*dim,dim.x*span);let lod=ag_terrain_phase_lod(shape.footprint,dim.x*span,maximum);let margin=vec2<f32>(0.5*exp2(min(lod+1.0,maximum)))/dim;\n");
    writeln!(code, "var total:{ty};").unwrap();
    let state = if cached {
        writeln!(code, "var ag_phases:AgPhase{mask};").unwrap();
        ",&ag_phases"
    } else {
        ""
    };
    code.push_str("let count=ag_terrain_sample_count(shape,margin);");
    writeln!(
        code,
        "if count==1u {{return ag_group_sample_{mask}(uv,origin,border,margin,lod,dim.x,enabled{state});}}"
    )
    .unwrap();
    code.push_str(
        "for(var i=0u;i<count;i++){\nlet point=ag_terrain_sample_point(uv,shape,i,count);\n",
    );
    writeln!(
        code,
        "let v=ag_group_sample_{mask}(point,origin,border,margin,lod,dim.x,enabled{state});"
    )
    .unwrap();
    for slot in slots {
        writeln!(code, "total.s{slot}+=v.s{slot};").unwrap();
    }
    code.push_str("}\n");
    for slot in slots {
        writeln!(code, "total.s{slot}/=f32(count);").unwrap();
    }
    code.push_str("return total; }\n");
}

fn layer(code: &mut String, slots: &[u32], ty: &str, mask: u8) {
    writeln!(code, "fn ag_group_layer_{mask}(p:vec3<f32>,g:vec3<f32>,dx:vec3<f32>,dy:vec3<f32>,inverse:f32,border:f32,origin:vec2<f32>,dim:vec2<f32>,maximum:f32,axes:vec3<f32>,signs:vec3<f32>,enabled:u32)->{ty} {{let span=0.5-2.0*border;var r:{ty};").unwrap();
    code.push_str("for(var axis=0u;axis<3u;axis++){let weight=axes[axis];if !(weight>0.0) {continue;}\nvar uv:vec2<f32>;var gx:vec2<f32>;var gy:vec2<f32>;var t:vec3<f32>;var b:vec3<f32>;var face:vec3<f32>;\nswitch axis {\n");
    for (index, (uv, t, b, face)) in PROJECTIONS.into_iter().enumerate() {
        let case = match index {
            0 => "case 0u",
            1 => "case 1u",
            _ => "default",
        };
        let (coord, gx, gy) = (
            uv.replace('P', "p"),
            uv.replace('P', "dx"),
            uv.replace('P', "dy"),
        );
        writeln!(
            code,
            "{case}: {{uv={coord};gx={gx};gy={gy};t={t};b={b};face={face};}}"
        )
        .unwrap();
    }
    code.push_str("}\n");
    projection(code, slots, mask);
    code.push_str("}\n");
    code.push_str("return r; }\n");
}

/// 已知单轴和一般三平面共用同一组纹理读取、法线反旋转和混合表达式。
fn projection(code: &mut String, slots: &[u32], mask: u8) {
    writeln!(code, "let v=ag_group_filter_{mask}(uv*inverse,gx*inverse*span,gy*inverse*span,origin,border,dim,maximum,enabled);").unwrap();
    for &slot in slots {
        if slot == 1 {
            // 合并槽只复用细节层的地址，法线仍需在白化投影前补回中尺度起伏。
            // 从原始导数取长轴，使单采样和多次各向异性采样采用同一过渡。
            let (_, tex, smp, _) = sampling::slot_info(slot);
            writeln!(code, "if (enabled & 2u)!=0u {{let major=max(length(gx*inverse*span*dim),length(gy*inverse*span*dim));let normal=ag_terrain_meso({tex},{smp},uv*inverse,origin,border,dim,span,major,maximum,v.s1);let n=normalize(normal*2.0-vec3<f32>(1.0));r.s1+=ag_terrain_whiteout(n,g,t,b,face)*weight;}}").unwrap();
        } else {
            writeln!(code, "r.s{slot}+=v.s{slot}*weight;").unwrap();
        }
    }
}

/// 只有实际整组尺寸和 mip 数相同、且原权重恰好只保留 Y 轴时，才可去掉两层动态循环。
/// 仍以原权重累加，不能将近零权重截断，也不能省略各向异性滤波或中尺度法线。
pub(super) fn single_y(code: &mut String, slots: &[u32], mask: u8) {
    let (uv, t, b, face) = PROJECTIONS[1];
    code.push_str("if axes.x==0.0 && axes.z==0.0 && axes.y>0.0");
    for slot in slots.iter().filter(|&&slot| slot != 2) {
        write!(code, " && all(info{slot}==info2)").unwrap();
    }
    let coord = uv.replace('P', "p");
    let gx = uv.replace('P', "dx");
    let gy = uv.replace('P', "dy");
    writeln!(code," {{let dim=vec2<f32>(info2.xy);let maximum=min(f32(info2.z-1u),log2(min(dim.x,dim.y))-1.0);let span=0.5-2.0*border;let inverse=1.0/meters[layer];let enabled={}u;let weight=axes.y;",mask&7).unwrap();
    writeln!(
        code,
        "let uv={coord};let gx={gx};let gy={gy};let t={t};let b={b};let face={face};"
    )
    .unwrap();
    projection(code, slots, mask);
    code.push_str("return r;}\n");
}

fn compose(code: &mut String, slots: &[u32], ty: &str, mask: u8) {
    writeln!(code, "fn ag_terrain_group_{mask}(p:vec3<f32>,g:vec3<f32>,dx:vec3<f32>,dy:vec3<f32>,weights:vec3<f32>,meters:vec3<f32>,border:f32)->{ty} {{").unwrap();
    // 元数据只随绑定的纹理变化。每种实际尺寸和 mip 链执行一次，只有组内槽可以读取。
    for &slot in slots {
        let (_, tex, _, _) = sampling::slot_info(slot);
        writeln!(
            code,
            "let info{slot}=vec3<u32>(textureDimensions({tex}),textureNumLevels({tex}));"
        )
        .unwrap();
    }
    writeln!(code, "let signs=select(vec3<f32>(-1.0),vec3<f32>(1.0),g>=vec3<f32>(0.0));let aw={STOCHASTIC_AXES};let axes=aw/max(dot(aw,vec3<f32>(1.0)),0.000001);var r:{ty};var pending={mask}u;").unwrap();
    code.push_str("loop {if pending==0u {break;}let first=firstTrailingBit(pending);\n");
    writeln!(code, "var info=info{};", slots[0]).unwrap();
    for &slot in &slots[1..] {
        writeln!(code, "if first=={slot}u {{info=info{slot};}}").unwrap();
    }
    code.push_str("var enabled=0u;\n");
    for &slot in slots {
        writeln!(code, "if all(info==info{slot}) {{enabled|=(1u<<{slot}u);}}").unwrap();
    }
    code.push_str("pending &= ~enabled;let dim=vec2<f32>(info.xy);let maximum=min(f32(info.z-1u),log2(min(dim.x,dim.y))-1.0);\n");
    code.push_str("for(var layer=0u;layer<3u;layer++){let weight=weights[layer];if weight==0.0 {continue;}let origin=vec2<f32>(select(0.0,0.5,layer==1u),select(0.0,0.5,layer==2u));\n");
    writeln!(code, "let v=ag_group_layer_{mask}(p,g,dx,dy,1.0/meters[layer],border,origin,dim,maximum,axes,signs,enabled);").unwrap();
    for &slot in slots {
        writeln!(
            code,
            "if (enabled & (1u<<{slot}u))!=0u {{r.s{slot}+=v.s{slot}*weight;}}"
        )
        .unwrap();
    }
    code.push_str("}}\n");
    if slots.contains(&1) {
        code.push_str("r.s1=normalize(r.s1);\n");
    }
    code.push_str("return r; }\n");
}

#[cfg(test)]
mod tests {
    use super::super::terrain_schedule::Projection;
    use super::generate;

    #[test]
    fn projection_changes_only_the_requested_operations() {
        for mask in [13, 14, 15] {
            for bits in 0u8..8 {
                let plan = Projection {
                    rows: bits & 1 != 0,
                    normal_first: bits & 2 != 0,
                    equal_maps: bits & 4 != 0,
                };
                let src = generate(mask, plan);
                let sample = src
                    .split_once("let tri=ag_terrain_triangle(uv);")
                    .unwrap()
                    .1;
                let sample = sample.split_once("return r;").unwrap().0;
                assert_eq!(sample.contains("let ag_row=select"), plan.rows);
                assert_eq!(
                    sample.matches("=ag_terrain_tap(").count(),
                    if plan.rows { 0 } else { 3 }
                );
                if mask == 15 {
                    let pos = |s| sample.find(s).unwrap();
                    assert_eq!(pos("r.s1+=") < pos("r.s0+="), plan.normal_first);
                    assert!(pos("r.s1+=") < pos("r.s2+="));
                }
                // 同尺寸快路必须保留逐组回退。每个实际槽仍按 0、1、2 取权重。
                assert_eq!(
                    src.contains(&format!("return ag_group_layer_{mask}(")),
                    plan.equal_maps
                );
                assert!(src.contains("pending &= ~enabled"));
                for slot in 0..3 {
                    let prefix = format!("r.s{slot}+=");
                    let lines: Vec<_> = sample.lines().filter(|s| s.starts_with(&prefix)).collect();
                    assert_eq!(lines.len(), if mask & (1 << slot) == 0 { 0 } else { 3 });
                    for (i, line) in lines.iter().enumerate() {
                        assert!(line.ends_with(&format!("*tri.weights[{i}];")));
                    }
                }
            }
        }
    }
}
