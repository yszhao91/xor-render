// 原HDR/材质准备循环的共同宿主装配，GPU时间线和8槽背压仍由Rust负责。
export async function renderReady(renderer,canvas,onFrame){
  for(let warm=0;warm<64;warm++){
    await renderer.render(canvas.width,canvas.height);
    const diagnostics=JSON.parse(renderer.diagnostics());
    onFrame(diagnostics);
    if(diagnostics.studio_ready)return diagnostics;
    await new Promise(done=>requestAnimationFrame(done));
  }
  throw new Error('HDR/IBL及当前材质派生在64个实际提交帧内尚未就绪');
}
