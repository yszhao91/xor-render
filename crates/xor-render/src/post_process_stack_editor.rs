use rcmg_game::Vec3;

/// 后处理效果类型
#[derive(Debug, Clone)]
pub enum PostProcessEffect {
    Tonemap(TonemapEffect),
    Bloom(BloomEffect),
    SSAO(SSAOEffect),
    ColorGrading(ColorGradingEffect),
    DepthOfField(DepthOfFieldEffect),
}

impl PostProcessEffect {
    pub fn is_enabled(&self) -> bool {
        match self {
            PostProcessEffect::Tonemap(e) => e.enabled,
            PostProcessEffect::Bloom(e) => e.enabled,
            PostProcessEffect::SSAO(e) => e.enabled,
            PostProcessEffect::ColorGrading(e) => e.enabled,
            PostProcessEffect::DepthOfField(e) => e.enabled,
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        match self {
            PostProcessEffect::Tonemap(e) => e.enabled = enabled,
            PostProcessEffect::Bloom(e) => e.enabled = enabled,
            PostProcessEffect::SSAO(e) => e.enabled = enabled,
            PostProcessEffect::ColorGrading(e) => e.enabled = enabled,
            PostProcessEffect::DepthOfField(e) => e.enabled = enabled,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            PostProcessEffect::Tonemap(_) => "Tonemap",
            PostProcessEffect::Bloom(_) => "Bloom",
            PostProcessEffect::SSAO(_) => "SSAO",
            PostProcessEffect::ColorGrading(_) => "Color Grading",
            PostProcessEffect::DepthOfField(_) => "Depth of Field",
        }
    }
}

/// 后处理栈
pub struct PostProcessStack {
    effects: Vec<PostProcessEffect>,
}

impl Default for PostProcessStack {
    fn default() -> Self {
        Self::new()
    }
}

impl PostProcessStack {
    pub fn new() -> Self {
        Self {
            effects: Vec::new(),
        }
    }

    pub fn add_effect(&mut self, effect: PostProcessEffect) {
        self.effects.push(effect);
    }

    pub fn remove_effect(&mut self, index: usize) -> Option<PostProcessEffect> {
        if index < self.effects.len() {
            Some(self.effects.remove(index))
        } else {
            None
        }
    }

    pub fn move_effect(&mut self, from: usize, to: usize) {
        if from < self.effects.len() && to < self.effects.len() {
            let effect = self.effects.remove(from);
            self.effects.insert(to, effect);
        }
    }

    pub fn get_effect(&self, index: usize) -> Option<&PostProcessEffect> {
        self.effects.get(index)
    }

    pub fn get_effect_mut(&mut self, index: usize) -> Option<&mut PostProcessEffect> {
        self.effects.get_mut(index)
    }

    pub fn effect_count(&self) -> usize {
        self.effects.len()
    }

    pub fn clear(&mut self) {
        self.effects.clear();
    }

    pub fn apply(&self, color: Vec3) -> Vec3 {
        let mut result = color;

        for effect in &self.effects {
            if !effect.is_enabled() {
                continue;
            }

            result = match effect {
                PostProcessEffect::Tonemap(e) => e.apply(result),
                PostProcessEffect::ColorGrading(e) => e.apply(result),
                PostProcessEffect::Bloom(e) => {
                    let bright = e.extract_bright(result);
                    e.blend(result, bright)
                }
                _ => result,
            };
        }

        result
    }
}

/// 后处理栈编辑器
pub struct PostProcessStackEditor {
    stack: PostProcessStack,
    preview_enabled: bool,
}

impl Default for PostProcessStackEditor {
    fn default() -> Self {
        Self::new()
    }
}

impl PostProcessStackEditor {
    pub fn new() -> Self {
        Self {
            stack: PostProcessStack::new(),
            preview_enabled: true,
        }
    }

    pub fn add_tonemap(&mut self, operator: TonemapOperator) {
        self.stack
            .add_effect(PostProcessEffect::Tonemap(TonemapEffect::new(operator)));
    }

    pub fn add_bloom(&mut self) {
        self.stack
            .add_effect(PostProcessEffect::Bloom(BloomEffect::new()));
    }

    pub fn add_ssao(&mut self) {
        self.stack
            .add_effect(PostProcessEffect::SSAO(SSAOEffect::new()));
    }

    pub fn add_color_grading(&mut self) {
        self.stack
            .add_effect(PostProcessEffect::ColorGrading(ColorGradingEffect::new()));
    }

    pub fn add_depth_of_field(&mut self) {
        self.stack
            .add_effect(PostProcessEffect::DepthOfField(DepthOfFieldEffect::new()));
    }

    pub fn remove_effect(&mut self, index: usize) -> bool {
        self.stack.remove_effect(index).is_some()
    }

    pub fn move_effect(&mut self, from: usize, to: usize) {
        self.stack.move_effect(from, to);
    }

    pub fn toggle_effect(&mut self, index: usize) {
        if let Some(effect) = self.stack.get_effect_mut(index) {
            let enabled = effect.is_enabled();
            effect.set_enabled(!enabled);
        }
    }

    pub fn get_stack(&self) -> &PostProcessStack {
        &self.stack
    }

    pub fn get_stack_mut(&mut self) -> &mut PostProcessStack {
        &mut self.stack
    }

    pub fn preview(&self, color: Vec3) -> Vec3 {
        if self.preview_enabled {
            self.stack.apply(color)
        } else {
            color
        }
    }

    pub fn toggle_preview(&mut self) {
        self.preview_enabled = !self.preview_enabled;
    }

    pub fn is_preview_enabled(&self) -> bool {
        self.preview_enabled
    }
}

#[cfg(test)]
mod tests;

#[path = "post_process_stack_editor/tone_bloom.rs"]
mod tone_bloom;
pub use tone_bloom::BloomBlendMode;
pub use tone_bloom::BloomEffect;
pub use tone_bloom::TonemapEffect;
pub use tone_bloom::TonemapOperator;
#[path = "post_process_stack_editor/effects.rs"]
mod effects;
pub use effects::ColorGradingEffect;
pub use effects::DepthOfFieldEffect;
pub use effects::SSAOEffect;
