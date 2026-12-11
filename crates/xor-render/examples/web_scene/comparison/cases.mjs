// 这里只定义已验证的7组共同场景；作者数组从原Rust例程导出。
export const cases=[
  {id:'lighting-directional',title:'方向光基础场景',description:'同一立方体、球体、地面与方向光。'},
  {id:'lighting-mixed',title:'九灯混合',description:'13个对象、9个点光/聚光，检查直接照明主通道成本。'},
  {id:'instances-64',title:'64个共享实例',description:'1m方块，1.5m间距；完整生成域与共享网格。'},
  {id:'instances-1024',title:'1024个共享实例',description:'47.5m见方的完整范围；同一相机，不靠裁角减少负载。'},
  {id:'material-matrix',title:'36球材质矩阵',description:'同一高细分网格与金属度/粗糙度参数。'},
  {id:'material-normal',title:'原始法线纹理',description:'同一原RGBA8法线与11级mip，6球强度对照。'},
  {id:'lighting-spot-shadow',title:'聚光阴影',description:'同一遮挡物、灯与512阴影图；过滤响应各自保留。'},
];
