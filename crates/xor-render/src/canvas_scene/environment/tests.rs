//! 公开环境值的serde旧场景默认与发布前规范化合同。
use super::*;
mod validation;
#[test]
fn environment_defaults_and_serialized_modes_keep_preview_contract() {
    let input: CanvasSceneEnvironment = serde_json::from_str("{}").unwrap();
    assert_eq!(input, CanvasSceneEnvironment::default());
    assert_eq!(
        (
            EnvironmentMode::Preview as u32,
            EnvironmentMode::Disabled as u32,
            EnvironmentMode::HdrIbl as u32
        ),
        (0, 1, 2)
    );
    let json = serde_json::to_string(&CanvasSceneEnvironmentUpdate {
        environment: input.clone(),
    })
    .unwrap();
    assert_eq!(
        serde_json::from_str::<CanvasSceneEnvironmentUpdate>(&json)
            .unwrap()
            .environment,
        input
    );
    assert!(serde_json::from_str::<CanvasSceneEnvironment>("{\"mode\":\"SolidColor\"}").is_err());
    assert!(serde_json::from_str::<CanvasSceneEnvironment>("{\"unexpected\":1}").is_err());
}
