//! ScenePost唯一固定输入ABI；物理像素rect和atlas分开，RGB既有linear/64单位。
/// 作者WGSL/Python模板遵从同一48B布局；不含相机矩阵或时间的第二状态。
pub const SCENE_POST_VIEW_WGSL: &str = include_str!("view.wgsl");
pub const SCENE_POST_VIEW_BYTES: u64 = 48;

/// 只读逐view值；空间为附件物理pixel，hdr_units只有颜色无量纲比例。
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ScenePostViewUniform {
    pub rect: [u32; 4],
    pub atlas_extent: [u32; 2],
}
impl ScenePostViewUniform {
    pub fn encode(self) -> [u8; SCENE_POST_VIEW_BYTES as usize] {
        let words = [
            self.rect[0],
            self.rect[1],
            self.rect[2],
            self.rect[3],
            self.atlas_extent[0],
            self.atlas_extent[1],
            1,
            0,
            0.015625f32.to_bits(),
            64.0f32.to_bits(),
            0,
            0,
        ];
        let mut bytes = [0; SCENE_POST_VIEW_BYTES as usize];
        for (out, word) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(words) {
            out.copy_from_slice(&word.to_le_bytes());
        }
        bytes
    }
}
