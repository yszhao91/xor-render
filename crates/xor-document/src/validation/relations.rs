//! 仅验证文档内部引用和有向依赖，不求解几何、编译脚本或修改其他文件。
use crate::NativeKind;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn ids(items: &Value) -> Result<BTreeSet<&str>, String> {
    let mut result = BTreeSet::new();
    for item in items.as_array().ok_or("缺少条目目录")? {
        let id = item["id"].as_str().ok_or("条目缺少身份")?;
        if !result.insert(id) {
            return Err(format!("条目身份重复：{id}"));
        }
    }
    Ok(result)
}
fn acyclic(edges: BTreeMap<&str, Vec<&str>>) -> Result<(), String> {
    // Kahn遍历每条边一次，避免深链/菱形DAG反复复制整条访问路径。
    let mut degree = BTreeMap::<&str, usize>::new();
    for (from, targets) in &edges {
        degree.entry(from).or_default();
        for target in targets {
            *degree.entry(target).or_default() += 1;
        }
    }
    let mut pending = degree
        .iter()
        .filter_map(|(id, n)| (*n == 0).then_some(*id))
        .collect::<Vec<_>>();
    let mut count = 0;
    while let Some(node) = pending.pop() {
        count += 1;
        for target in edges.get(node).into_iter().flatten() {
            let n = degree.get_mut(target).expect("每个关系端点已计数");
            *n -= 1;
            if *n == 0 {
                pending.push(target);
            }
        }
    }
    if count != degree.len() {
        return Err("依赖关系存在循环".into());
    }
    Ok(())
}
pub(super) fn validate(kind: NativeKind, p: &Value, deps: &BTreeSet<&str>) -> Result<(), String> {
    use NativeKind::*;
    // 不同类型中同名字段含义不同，只检查明确的外部依赖位置。
    let fields: &[&str] = match kind {
        Study | Texture | Run | State | Result => &["source"],
        Material => &["base_color_texture"],
        Terrain => &["height_source", "material"],
        Environment => &["sky_texture"],
        Vegetation => &["region"],
        _ => &[],
    };
    let check_ref = |v: &Value| -> std::result::Result<(), String> {
        if let Some(id) = v.as_str()
            && !deps.contains(id)
        {
            return Err(format!("引用未在dependencies登记：{id}"));
        }
        Ok(())
    };
    for field in fields {
        check_ref(&p[*field])?;
    }
    match kind {
        Generator | AnimationGraph | Behavior | AudioGraph | Effect => {
            let nodes = ids(&p["nodes"])?;
            let mut edges = BTreeMap::<&str, Vec<&str>>::new();
            for e in p["edges"].as_array().ok_or("缺少图连接")? {
                let from = e["from"].as_str().ok_or("连接缺少来源")?;
                let to = e["to"].as_str().ok_or("连接缺少目标")?;
                if !nodes.contains(from) || !nodes.contains(to) {
                    return Err("图连接目标不存在".into());
                }
                edges.entry(from).or_default().push(to);
            }
            for output in p["outputs"].as_array().ok_or("缺少输出")? {
                if !nodes.contains(output.as_str().ok_or("输出无效")?) {
                    return Err("图输出节点不存在".into());
                }
            }
            // 行为/音频状态图可有反馈；生成图不允许数据依赖循环。
            if kind == Generator {
                acyclic(edges)?;
            }
        }
        Assembly => {
            let components = ids(&p["components"])?;
            ids(&p["mates"])?;
            for c in p["components"].as_array().ok_or("缺少组件目录")? {
                check_ref(&c["source"])?;
            }
            for mate in p["mates"].as_array().ok_or("缺少配合目录")? {
                if !components.contains(mate["first"].as_str().unwrap_or_default())
                    || !components.contains(mate["second"].as_str().unwrap_or_default())
                    || mate["first"] == mate["second"]
                {
                    return Err("配合必须引用两个存在且不同的组件".into());
                }
            }
        }
        Sketch => {
            let geometry = ids(&p["geometry"])?;
            ids(&p["constraints"])?;
            for c in p["constraints"].as_array().ok_or("缺少约束目录")? {
                for target in c["targets"].as_array().ok_or("约束缺少目标")? {
                    if !geometry.contains(target.as_str().unwrap_or_default()) {
                        return Err("草图约束目标不存在".into());
                    }
                }
            }
        }
        Skeleton | Schedule => {
            let key = if kind == Skeleton { "bones" } else { "tasks" };
            let entries = ids(&p[key])?;
            let mut edges = BTreeMap::new();
            for item in p[key].as_array().ok_or("缺少关系目录")? {
                let links = if kind == Skeleton {
                    item["parent"].as_str().into_iter().collect::<Vec<_>>()
                } else {
                    item["predecessors"]
                        .as_array()
                        .ok_or("缺少前置任务")?
                        .iter()
                        .filter_map(Value::as_str)
                        .collect()
                };
                if links.iter().any(|link| !entries.contains(link)) {
                    return Err("父骨骼/前置任务不存在".into());
                }
                edges.insert(item["id"].as_str().ok_or("条目身份无效")?, links);
            }
            acyclic(edges)?;
        }
        Constraint => {
            ids(&p["variables"])?;
            ids(&p["equations"])?;
            for var in p["variables"].as_array().ok_or("缺少变量")? {
                let v = var["value"].as_f64().ok_or("变量值无效")?;
                if v < var["minimum"].as_f64().ok_or("变量下界无效")?
                    || v > var["maximum"].as_f64().ok_or("变量上界无效")?
                {
                    return Err("变量值超出声明边界".into());
                }
            }
        }
        Table => {
            ids(&p["columns"])?;
            ids(&p["rows"])?;
            let columns = p["columns"].as_array().ok_or("缺少列")?;
            for row in p["rows"].as_array().ok_or("缺少数据行")? {
                let cells = row["values"].as_object().ok_or("数据行无效")?;
                if cells.len() != columns.len() {
                    return Err("数据行宽度与列定义不一致".into());
                }
                for column in columns {
                    let cell = cells
                        .get(column["id"].as_str().unwrap_or_default())
                        .ok_or("数据行缺少具名列")?;
                    let valid = cell.is_null()
                        || match column["type"].as_str() {
                            Some("string") => cell.is_string(),
                            Some("number") => cell.is_number(),
                            Some("boolean") => cell.is_boolean(),
                            _ => false,
                        };
                    if !valid {
                        return Err("表格单元格类型与列定义不一致".into());
                    }
                }
            }
        }
        Animation | Sequence => {
            ids(&p["tracks"])?;
            let duration = p["duration_seconds"].as_f64().ok_or("时长无效")?;
            for track in p["tracks"].as_array().ok_or("缺少轨道")? {
                let mut last = -1.0;
                for key in track["keys"].as_array().ok_or("缺少关键帧")? {
                    let time = key["time"].as_f64().ok_or("关键帧时间无效")?;
                    if time <= last || time > duration {
                        return Err("关键帧需严格递增且在片段时长内".into());
                    }
                    last = time;
                }
            }
        }
        Drawing => {
            ids(&p["views"])?;
            ids(&p["annotations"])?;
            for view in p["views"].as_array().ok_or("缺少视图")? {
                check_ref(&view["source"])?;
            }
        }
        Vegetation => {
            ids(&p["species"])?;
            for s in p["species"].as_array().ok_or("缺少物种")? {
                check_ref(&s["model"])?;
                if s["min_scale"].as_f64() > s["max_scale"].as_f64() {
                    return Err("散布尺寸下界超过上界".into());
                }
            }
        }
        Run => {
            check_ref(&p["checkpoint"])?;
            check_ref(&p["events"])?;
        }
        State => {
            ids(&p["objects"])?;
        }
        Result => {
            ids(&p["quantities"])?;
            for r in p["artifacts"].as_array().ok_or("缺少产物")? {
                check_ref(r)?;
            }
        }
        Report => {
            ids(&p["sections"])?;
            for s in p["sections"].as_array().ok_or("缺少章节")? {
                check_ref(&s["source"])?;
            }
        }
        Ui => {
            validate_ui(&p["root"], &mut BTreeSet::new(), 0)?;
        }
        Environment
            if p["sun_direction"]
                .as_array()
                .is_some_and(|v| v.iter().all(|x| x.as_f64() == Some(0.0))) =>
        {
            return Err("太阳方向不能是零向量".into());
        }
        _ => {}
    }
    Ok(())
}
fn validate_ui<'a>(
    node: &'a Value,
    ids: &mut BTreeSet<&'a str>,
    depth: usize,
) -> Result<(), String> {
    if depth > 32 || !ids.insert(node["id"].as_str().ok_or("界面节点缺少身份")?) {
        return Err("界面节点重复或深度超过32层".into());
    }
    for child in node["children"].as_array().ok_or("界面节点缺少children")? {
        validate_ui(child, ids, depth + 1)?;
    }
    Ok(())
}
