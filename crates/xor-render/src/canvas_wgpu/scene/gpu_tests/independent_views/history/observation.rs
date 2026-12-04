//! 保存实际Selected/History/224B slab；每行期望由逻辑view token与作者源独立检查。
use super::super::{fixture as f, *};
use crate::canvas_wgpu::resource_budget::ResourceLease;

pub(super) struct State {
    pub selected: Vec<u32>,
    pub history: Vec<u32>,
    params: Vec<u32>,
    stride: usize,
}
impl State {
    pub fn read(renderer: &WgpuCanvasRenderer, context: &Arc<GpuContext>, label: &str) -> Self {
        let lod = renderer.scene.lod.as_ref().unwrap();
        let (params, stride) = lod.test_history_params();
        Self {
            selected: f::words(context, lod.test_outputs()[0], &format!("{label}-selected")),
            history: f::words(context, lod.test_history(), &format!("{label}-history")),
            params: f::words(context, params, &format!("{label}-params")),
            stride: stride as usize / 4,
        }
    }
    pub fn token(&self, output: usize) -> [u32; 4] {
        self.params[output * self.stride + 52..output * self.stride + 56]
            .try_into()
            .unwrap()
    }
    pub fn tokens(&self) -> [[u32; 4]; 3] {
        std::array::from_fn(|slot| self.token(slot))
    }
    pub fn row(&self, output: usize) -> &[u32] {
        let first = self.token(output)[0] as usize * 8; // 此小fixture只有一个真实source。
        &self.history[first..first + 8]
    }
    pub fn assert_rows(&self) {
        for output in 0..3 {
            let token = self.token(output);
            assert_eq!(token[3], 1);
            assert_ne!(&token[1..3], &[0; 2]);
            let row = self.row(output);
            assert_eq!(row[3], self.selected[output]);
            assert_eq!(&row[4..], &[token[1], token[2], 1, 0]);
        }
    }
}
pub(super) fn same_owners(
    renderer: &WgpuCanvasRenderer,
    owners: &[(wgpu::Buffer, ResourceLease); 11],
) {
    let current = renderer
        .scene
        .lod
        .as_ref()
        .unwrap()
        .test_allocation_owners();
    for (a, b) in owners.iter().zip(&current) {
        assert_eq!(a.0, b.0);
        assert!(a.1.same_allocation(&b.1));
    }
}
