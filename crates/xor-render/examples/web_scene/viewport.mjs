// 浏览器仅负责CSS到物理像素映射；不在JS复制渲染器或抗锯齿算法。
export function physicalViewport(width, height, ratio, limit) {
  if (![width, height, ratio, limit].every(Number.isFinite)
      || width <= 0 || height <= 0 || ratio <= 0 || limit < 1) return null;
  const scale = Math.min(ratio, Math.floor(limit) / Math.max(width, height));
  return {width: Math.max(1, Math.round(width * scale)),
    height: Math.max(1, Math.round(height * scale)), ratio: scale};
}

export function syncViewport(canvas, limit, ratio = window.devicePixelRatio || 1) {
  const bounds = canvas.getBoundingClientRect();
  const size = physicalViewport(bounds.width, bounds.height, ratio, limit);
  if (!size) return false; // 隐藏/零面积不调整附件尺寸，恢复后重新观察。
  const changed = canvas.width !== size.width || canvas.height !== size.height;
  if (changed) { canvas.width = size.width; canvas.height = size.height; }
  canvas.dataset.pixelRatio = String(size.ratio);
  return changed;
}

export function observeViewport(canvas, redraw) {
  let queued = false, disposed = false, frame;
  const schedule = () => {
    if (queued || disposed) return;
    queued = true;
    frame = requestAnimationFrame(() => {queued = false; if (!disposed) redraw();});
  };
  const observer = new ResizeObserver(schedule);
  observer.observe(canvas);
  // 跨屏幕及浏览器缩放可能改变DPR但不改变CSS布局。
  let query, lastRatio;
  const densityChanged = () => {
    lastRatio = window.devicePixelRatio || 1;
    query?.removeEventListener('change', densityChanged);
    query = matchMedia(`(resolution: ${lastRatio}dppx)`);
    query.addEventListener('change', densityChanged, {once: true});
    schedule();
  };
  densityChanged();
  // 部分宿主/Chrome设备模拟改变DPR却不发任何尺寸或媒体事件。
  // 仅低频比较标量；密度未变不排RAF、不重绘，也不提交GPU帧，隐藏页不检查。
  const checkDensity = () => {
    if (!document.hidden && (window.devicePixelRatio || 1) !== lastRatio) densityChanged();
  };
  const timer = setInterval(checkDensity, 250);
  document.addEventListener('visibilitychange', checkDensity);
  return () => {
    disposed = true; observer.disconnect(); clearInterval(timer); cancelAnimationFrame(frame);
    query?.removeEventListener('change', densityChanged);
    document.removeEventListener('visibilitychange', checkDensity);
  };
}
