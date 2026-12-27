//! 仅比较同视图、同阶段、同槽的相邻绑定。切换管线必须重发，首次绑定仍保活整帧。
pub(in crate::canvas_wgpu::scene) fn rebind<T: Eq>(
    last: &mut Option<T>,
    current: T,
    pipeline_changed: bool,
    reuse: bool,
) -> bool {
    if !reuse {
        return true;
    }
    if !pipeline_changed && last.as_ref() == Some(&current) {
        return false;
    }
    *last = Some(current);
    true
}

#[cfg(test)]
mod tests {
    use super::rebind;
    #[test]
    fn initial_none_is_an_actual_binding_and_pipeline_invalidates() {
        let mut last = None;
        assert!(rebind(&mut last, None, false, true));
        assert!(!rebind(&mut last, None, false, true));
        assert!(rebind(&mut last, Some(12), false, true));
        assert!(rebind(&mut last, Some(12), true, true));
        assert!(!rebind(&mut last, Some(12), false, true));
        assert!(rebind(&mut last, None, false, true));
        assert!(rebind(&mut last, None, false, false));
    }
}
