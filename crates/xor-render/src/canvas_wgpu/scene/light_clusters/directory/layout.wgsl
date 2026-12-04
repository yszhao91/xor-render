// ABI64：全部偏移均由CPU纯布局checked；原灯表与camera不在这里复制。
struct DirectoryParams {
    grid: vec4<u32>, output: vec4<u32>, scan: vec4<u32>, execution: vec4<u32>,
};
@group(0) @binding(0) var<storage, read_write> directory_scratch: array<u32>;
@group(0) @binding(1) var<storage, read_write> directory_mask: array<u32>;
@group(0) @binding(2) var<uniform> directory: DirectoryParams;

fn directory_index(group: vec3<u32>, lane: u32) -> u32 {
    return (group.y * directory.execution.x + group.x) * 64u + lane;
}
fn cell_word(cell: u32, word: u32) -> u32 {
    let tile = cell % directory.grid.x;
    let slice = cell / directory.grid.x;
    let xy = tile * directory.grid.y + word;
    let z = directory.grid.x * directory.grid.y + slice * directory.grid.y + word;
    return directory_mask[xy] & directory_mask[z];
}
