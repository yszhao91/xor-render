// 观察原生产PSO，不把源码哈希、墙钟或预期数值冒充GPU缓存命中。
let sequence=0;
export async function runPsoExperiment(renderer,values,mode,source,render){
  const table=document.getElementById('pso-results');table.replaceChildren();
  const report={status:'running',rows:[]};
  const show=()=>{document.getElementById('pso-report').textContent=JSON.stringify(report,null,2);};
  const step=async(label,change)=>{
    change();const diagnostic=await render(),pso=diagnostic.frame.scene_programs;
    if(!pso.recorded)throw new Error('当前后端没有记录Scene程序计数，不能显示为0');
    const record={step:label,created:pso.frame_created_pipelines,retained:pso.prepared_pipelines,limit:pso.pipeline_limit};
    report.rows.push(record);
    const row=document.createElement('tr');
    for(const value of [label,record.created,`${record.retained} / ${record.limit}`]){
      const cell=document.createElement('td');cell.textContent=String(value);row.append(cell);
    }
    table.append(row);show();return diagnostic;
  };
  // 每次请求确实不同的运算常量，不靠修改注释制造“新Shader”。
  const frequency=16+(++sequence)*0.125;
  const variant=`# xsl-language: python\ndef material():\n    p = world_position()\n    bands = 0.5 + 0.5 * sin(p.y * ${frequency}) * cos(p.x * 0.5)\n    base = mix(param("base_color").rgb, vec3(0.7, 0.78, 0.86), bands * 0.25)\n    return surface(base_color=base, metallic=param("metallic"), roughness=param("roughness"))\n`;
  let restored=false,primary;
  try{
    await step('原程序热帧',()=>{});
    await step('首次新变体',()=>renderer.apply_xsl(variant));
    await step('同变体复用',()=>{});
    const changed=Float32Array.from(values);changed[3]=values[3]===0.63?0.37:0.63;
    await step('仅修改材质参数',()=>renderer.configure(changed,mode));
    // 移出全部渲染引用的程序按原目录退役，恢复时应重新准备。
    const last=await step('恢复已退役原程序（重新准备）',()=>{renderer.apply_xsl(source);renderer.configure(values,mode);});
    restored=true;report.status='completed';show();return last;
  }catch(error){primary=error;report.status='failed';report.error=String(error);show();throw error;}
  finally{
    try{
      if(!restored){renderer.apply_xsl(source);renderer.configure(values,mode);}
      if(!restored)await render();
    }catch(error){report.recovery_error=String(error);show();throw new AggregateError([primary,error].filter(Boolean),'PSO实验与恢复失败');}
  }
}
