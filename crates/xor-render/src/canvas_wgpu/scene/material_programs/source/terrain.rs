//! 同一atlas采样生成器服务旧三层PBR和新共享ARM层，保持原采样/LOD算法。
pub(super) fn function(slot: u32, stochastic: bool) -> String {
    super::terrain_layers::function(slot, None, stochastic)
}
pub(super) fn arm_function(layer: u8, stochastic: bool) -> String {
    super::terrain_layers::function(2, Some(layer), stochastic)
}

#[cfg(test)]
mod color_variation_tests;
#[cfg(test)]
mod gpu_probe;
#[cfg(test)]
mod noise_tests;
#[cfg(test)]
mod stochastic_tests;
