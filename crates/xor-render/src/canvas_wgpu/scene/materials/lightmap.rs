//! 静态Lightmap资格/实际资源绑定；不建立第二纹理管理器或作者proof。
mod bindings;
mod candidate;
mod deferred;
mod frame;
mod key;
mod planning;
mod receivers;
#[cfg(test)]
mod test_access;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) mod test_fixture;
#[cfg(test)]
mod tests;
pub(in crate::canvas_wgpu) use candidate::LightmapFramePlan;
pub(in crate::canvas_wgpu) use planning::LightmapSceneInputs;
pub(in crate::canvas_wgpu::scene) mod diffuse;
pub(in crate::canvas_wgpu::scene) use key::LightmapBindingKey;
pub(in crate::canvas_wgpu) use receivers::LightmapReceiverPlan;
