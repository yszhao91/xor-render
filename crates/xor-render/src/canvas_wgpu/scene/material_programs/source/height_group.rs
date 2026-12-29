//! 随机三平面微高度图。先按层取得未混合颜色、法线和完整 ARM，再使用原图权重合成。
//! 只有原图明确共享比例、边界、层号及权重时才共用投影；每种真实纹理尺寸独立取样。
use super::terrain_layers::STOCHASTIC_AXES;
use std::fmt::Write;
use xor_asset::{CompiledMaterialGraph, MaterialGraphOperation as Op};

pub(super) struct HeightGroup {
    samples: [u32; 3],
    weights: u32,
    maps: Vec<(usize, u32)>,
    pub mask: u8,
}

pub(super) fn plan(
    graph: &CompiledMaterialGraph,
    reachable: &[bool],
    gates: &[Option<(u32, usize)>],
) -> Option<HeightGroup> {
    if !graph.terrain_sampling().is_stochastic() {
        return None;
    }
    let code = graph.instructions();
    let (node, weights, samples) =
        code.iter()
            .enumerate()
            .find_map(|(i, o)| match &o.operation {
                Op::TerrainHeightWeights {
                    weights,
                    arm_samples,
                    ..
                } if reachable[i] => Some((i, *weights, *arm_samples)),
                _ => None,
            })?;
    let mut inputs = None;
    for (channel, &n) in samples.iter().enumerate() {
        if gates[n as usize] != Some((weights, channel)) {
            return None;
        }
        let Op::TerrainArmSample {
            layer,
            meters_per_tile,
            gutter_fraction,
        } = &code[n as usize].operation
        else {
            return None;
        };
        let key = (*meters_per_tile, gutter_fraction.to_bits());
        if usize::from(*layer) != channel || inputs.replace(key).is_some_and(|v| v != key) {
            return None;
        }
    }
    let mut maps = Vec::new();
    let mut mask = 12; // 位3是完整的 ARM.a，位2为原 ARM 槽。
    for (i, op) in code.iter().enumerate() {
        if !reachable[i] {
            continue;
        }
        if let Op::TerrainSample {
            weights: w,
            slot,
            meters_per_tile,
            gutter_fraction,
        } = &op.operation
        {
            if *w as usize != node || inputs != Some((*meters_per_tile, gutter_fraction.to_bits()))
            {
                continue;
            }
            let index = slot.ordinal();
            if index >= 2 {
                return None;
            }
            mask |= 1 << index;
            maps.push((i, index));
        }
    }
    (!maps.is_empty()).then_some(HeightGroup {
        samples,
        weights: node as u32,
        maps,
        mask,
    })
}

impl HeightGroup {
    /// 第一条 ARM 指令之前，权重和共用尺度节点已由 gates 与图的拓扑序证明可读。
    pub fn first(&self, node: usize) -> bool {
        self.samples.iter().min().copied() == Some(node as u32)
    }

    pub fn layer(&self, node: usize) -> Option<usize> {
        self.samples.iter().position(|n| *n as usize == node)
    }
    pub fn combine(&self, node: usize) -> Option<String> {
        let slot = self.maps.iter().find(|(i, _)| *i == node)?.1;
        let weights = self.weights;
        let term = |channel: usize| format!("ag_layer{channel}.s{slot}*ag1_n{weights}[{channel}]");
        let sum = format!("{}+{}+{}", term(0), term(1), term(2));
        Some(if slot == 1 {
            format!("normalize({sum})")
        } else {
            sum
        })
    }
}

/// 运行期按纹理尺寸和 Mip 分类。离线图里只有槽号，不可假定 ARM、法线和颜色同分辨率。
pub(super) fn compose(code: &mut String, slots: &[u32], ty: &str, mask: u8) {
    let shared = crate::canvas_wgpu::scene::split_light::shared_terrain();
    let inputs = "p:vec3<f32>,g:vec3<f32>,dx:vec3<f32>,dy:vec3<f32>,meters:vec3<f32>,border:f32";
    // 微高度组已证明三层共用坐标系、图集绑定和边界。只缓存静态投影参数，
    // 不缓存跨像素的导数、权重或任何受雨雪和天空遮挡影响的量。
    if shared {
        writeln!(code, "struct AgStatic{mask} {{signs:vec3f,axes:vec3f,").unwrap();
        for slot in slots {
            writeln!(code, "info{slot}:vec3u,").unwrap();
        }
        writeln!(code, "}} fn ag_static_{mask}(g:vec3f)->AgStatic{mask} {{").unwrap();
    } else {
        writeln!(code, "fn ag_height_{mask}({inputs},layer:u32)->{ty} {{").unwrap();
    }
    for &slot in slots {
        let (_, tex, _, _) = super::sampling::slot_info(slot);
        writeln!(
            code,
            "let info{slot}=vec3<u32>(textureDimensions({tex}),textureNumLevels({tex}));"
        )
        .unwrap();
    }
    writeln!(code,"let signs=select(vec3<f32>(-1.0),vec3<f32>(1.0),g>=vec3<f32>(0.0));let aw={STOCHASTIC_AXES};let axes=aw/max(dot(aw,vec3<f32>(1.0)),0.000001);").unwrap();
    if shared {
        write!(code, "return AgStatic{mask}(signs,axes").unwrap();
        for slot in slots {
            write!(code, ",info{slot}").unwrap();
        }
        writeln!(code,");}} fn ag_height_{mask}({inputs},layer:u32,data:AgStatic{mask})->{ty} {{let signs=data.signs;let axes=data.axes;").unwrap();
        for slot in slots {
            writeln!(code, "let info{slot}=data.info{slot};").unwrap();
        }
    }
    writeln!(code, "var r:{ty};var pending={}u;", mask & 7).unwrap();
    code.push_str("let origin=vec2<f32>(select(0.0,0.5,layer==1u),select(0.0,0.5,layer==2u));\n");
    super::terrain_group_shader::single_y(code, slots, mask);
    if super::terrain_schedule::projection() {
        // 同尺寸、同 mip 数的斜面直接用编译期槽掩码。异尺寸仍逐组读取。
        code.push_str("if true");
        for slot in slots.iter().filter(|&&s| s != 2) {
            write!(code, " && all(info{slot}==info2)").unwrap();
        }
        writeln!(code, " {{let dim=vec2<f32>(info2.xy);let maximum=min(f32(info2.z-1u),log2(min(dim.x,dim.y))-1.0);return ag_group_layer_{mask}(p,g,dx,dy,1.0/meters[layer],border,origin,dim,maximum,axes,signs,{}u);}}",mask&7).unwrap();
    }
    code.push_str(
        "loop {if pending==0u {break;}let first=firstTrailingBit(pending);var info=info2;\n",
    );
    for &slot in slots {
        if slot != 2 {
            writeln!(code, "if first=={slot}u {{info=info{slot};}}").unwrap();
        }
    }
    code.push_str("var enabled=0u;\n");
    for &slot in slots {
        writeln!(code, "if all(info==info{slot}) {{enabled|=(1u<<{slot}u);}}").unwrap();
    }
    code.push_str("pending &= ~enabled;let dim=vec2<f32>(info.xy);let maximum=min(f32(info.z-1u),log2(min(dim.x,dim.y))-1.0);\n");
    writeln!(code,"let v=ag_group_layer_{mask}(p,g,dx,dy,1.0/meters[layer],border,origin,dim,maximum,axes,signs,enabled);").unwrap();
    for &slot in slots {
        writeln!(
            code,
            "if (enabled & (1u<<{slot}u))!=0u {{r.s{slot}=v.s{slot};}}"
        )
        .unwrap();
    }
    code.push_str("}return r;}\n");
}
