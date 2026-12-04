//! CPU准备结果只经一个已验证事务安装目录和此刻的标量；本入口不创建GPU资源。
use crate::{
    canvas_scene::CanvasSceneEnvironment,
    canvas_wgpu::{CanvasRenderError, WgpuCanvasRenderer},
    production::{validate_environment_identities, RenderEnvironmentAsset},
};

const MAX_PREPARED_ENVIRONMENT_ENTRIES: usize = 64;

struct Installation {
    assets: Vec<RenderEnvironmentAsset>,
    input: CanvasSceneEnvironment,
    revision: u64,
    source_changed: bool,
}

impl WgpuCanvasRenderer {
    /// 安装当前有效CPU结果和宿主最新标量；调用者先检查准备handle的latest权限。
    /// 全部预检失败时目录、场景修订和dirty不变；借用资产避免拒绝时释放最后大载荷。
    pub fn install_prepared_environment(
        &mut self,
        asset: &RenderEnvironmentAsset,
        input: &CanvasSceneEnvironment,
    ) -> Result<bool, CanvasRenderError> {
        self.scene.validate_prepared_environment_source(asset)?;
        let Some(plan) = plan_installation(
            &self.asset_snapshot.environments,
            &self.scene_snapshot.environment,
            self.scene_revision,
            asset,
            input,
        )?
        else {
            return Ok(false);
        };
        // 上述预检后只移动有界目录/共享Arc与规范标量，没有可失败或像素工作。
        self.environment_source_dirty |= plan.source_changed;
        self.asset_snapshot.environments = plan.assets;
        self.install_environment(plan.input);
        self.scene_revision = plan.revision;
        self.source_cursor = None;
        Ok(true)
    }
}

fn plan_installation(
    previous: &[RenderEnvironmentAsset],
    current: &CanvasSceneEnvironment,
    revision: u64,
    asset: &RenderEnvironmentAsset,
    input: &CanvasSceneEnvironment,
) -> Result<Option<Installation>, CanvasRenderError> {
    let invalid = |reason| CanvasRenderError::InvalidEnvironment { reason };
    let input = input.validate().map_err(|e| invalid(e.reason()))?;
    if input.asset_key.as_ref() != Some(asset.asset_key()) {
        return Err(invalid("准备结果与当前环境源key不匹配"));
    }
    if previous.len() > MAX_PREPARED_ENVIRONMENT_ENTRIES {
        return Err(invalid("异步环境入口最多管理64个目录项"));
    }
    validate_environment_identities(previous, std::slice::from_ref(asset))
        .map_err(|_| CanvasRenderError::EnvironmentIdentityCollision)?;
    let previous_selected = previous
        .iter()
        .find(|a| Some(a.asset_key()) == current.asset_key.as_ref());
    let source_changed = current.asset_key != input.asset_key || previous_selected != Some(asset);
    if !source_changed && current == &input {
        return Ok(None);
    }
    let revision = revision
        .checked_add(1)
        .ok_or_else(|| invalid("场景输入修订已耗尽"))?;
    let mut assets: Vec<_> = previous
        .iter()
        .filter(|a| a.asset_key() != asset.asset_key())
        .cloned()
        .collect();
    if assets.len() == MAX_PREPARED_ENVIRONMENT_ENTRIES {
        return Err(invalid("异步环境入口最多管理64个目录项"));
    }
    // 同identity的物理新副本不替换已经持有的源；其退休由准备服务负责。
    let selected = previous
        .iter()
        .find(|a| a.asset_key() == asset.asset_key() && *a == asset);
    assets.push(selected.unwrap_or(asset).clone());
    Ok(Some(Installation {
        assets,
        input,
        revision,
        source_changed,
    }))
}

#[cfg(test)]
mod tests;
