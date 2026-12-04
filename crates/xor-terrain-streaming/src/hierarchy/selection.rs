use super::{
    TileHierarchy, TileNode, TileProjection, TileSelection, TileSelectionBudget, TileView,
};

impl TileHierarchy {
    /// 就绪回调必须表示完整内容依赖可用；可见性回调接收(节点索引,视图索引)。
    /// 剔除只由宿主的权威包围体/视锥核判定；没有证明时返回 true，不能猜测不可见。
    /// 本内核只做层次切换，不复制剔除算法。只读树可由多个宿主共享。
    pub fn select(
        &self,
        views: &[TileView],
        budget: TileSelectionBudget,
        mut ready: impl FnMut(usize) -> bool,
        mut visible: impl FnMut(usize, usize) -> bool,
    ) -> Result<TileSelection, String> {
        if views.is_empty() || views.len() > 64 || budget.maximum_visited == 0 {
            return Err("瓦片选择需要 1..64 个视图和非零遍历预算".into());
        }
        for view in views {
            view.validate()?;
        }
        let mut traversal = Traversal {
            hierarchy: self,
            views,
            budget,
            ready: &mut ready,
            visible: &mut visible,
            result: TileSelection::default(),
        };
        traversal.result.complete = traversal.visit(self.root, 0);
        Ok(traversal.result)
    }
}

struct Traversal<'a, R, V> {
    hierarchy: &'a TileHierarchy,
    views: &'a [TileView],
    budget: TileSelectionBudget,
    ready: &'a mut R,
    visible: &'a mut V,
    result: TileSelection,
}

impl<R: FnMut(usize) -> bool, V: FnMut(usize, usize) -> bool> Traversal<'_, R, V> {
    fn visit(&mut self, index: usize, reserved_siblings: usize) -> bool {
        if self.result.visited >= self.budget.maximum_visited {
            self.result.budget_limited = true;
            return false;
        }
        self.result.visited += 1;
        let node = &self.hierarchy.nodes[index];
        let mut visible = false;
        let mut refine = false;
        for (view_index, view) in self.views.iter().enumerate() {
            if (self.visible)(index, view_index) {
                visible = true;
                refine |= screen_error(node, view) > view.maximum_error_pixels;
            }
        }
        if !visible {
            return true;
        }
        let ready = node.content.is_some() && (self.ready)(index);
        if node.content.is_some() && !ready {
            if self.result.requests.len() < self.budget.maximum_requests {
                self.result.requests.push(index);
            } else {
                self.result.budget_limited = true;
            }
        }
        if node.children.is_empty() {
            self.result.unresolved_leaves += usize::from(refine);
        } else if refine || !ready {
            // 部分子块不能替换整个父块；一处未就绪即回退完整父内容。
            let saved = self.result.selected.len();
            let mut covered = true;
            if node.children.len()
                > self.budget.maximum_visited - self.result.visited - reserved_siblings
            {
                self.result.budget_limited = true;
                covered = false;
            } else {
                for (offset, child) in node.children.iter().enumerate() {
                    // 为每个尚未访问的兄弟保留一次访问，不能把预算全花在首个子树，
                    // 否则已有完整 Ready 树也会每帧退回最粗根块而无法细化。
                    covered &=
                        self.visit(*child, reserved_siblings + node.children.len() - offset - 1);
                }
            }
            if covered {
                return true;
            }
            self.result.selected.truncate(saved);
        }
        if ready {
            self.result.selected.push(index);
        }
        ready
    }
}

fn screen_error(node: &TileNode, view: &TileView) -> f64 {
    if node.geometric_error == 0.0 {
        return 0.0;
    }
    let pixels_per_meter = match view.projection {
        TileProjection::Orthographic { vertical_size } => {
            f64::from(view.height_pixels) / vertical_size
        }
        TileProjection::Perspective {
            vertical_fov_radians,
        } => {
            let delta: [f64; 3] = std::array::from_fn(|i| node.center[i] - view.position[i]);
            let distance = delta[0].hypot(delta[1]).hypot(delta[2]) - node.radius;
            if distance <= 0.0 {
                return f64::INFINITY;
            }
            f64::from(view.height_pixels) / (2.0 * (vertical_fov_radians * 0.5).tan() * distance)
        }
    };
    node.geometric_error * pixels_per_meter
}
