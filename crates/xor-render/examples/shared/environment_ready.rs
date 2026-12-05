//! 示例只在当前材质真正需要的环境派生均可采样时报告就绪。
use xor_render::{canvas_scene::EnvironmentMode, production::EnvironmentDiagnostics};

pub(super) fn hdr_ready(environment: &EnvironmentDiagnostics) -> bool {
    environment.recorded
        && environment.ready
        && environment.supported_cook
        && environment.supported_sampling
        && environment.actual_mode == EnvironmentMode::HdrIbl
        && (!environment.sheen_requested
            || (environment.sheen_energy_ready && environment.sheen_environment_ready))
        && environment
            .source_size
            .iter()
            .all(|dimension| *dimension > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheen_requires_both_current_derived_resources() {
        let mut environment = EnvironmentDiagnostics {
            recorded: true,
            ready: true,
            supported_cook: true,
            supported_sampling: true,
            actual_mode: EnvironmentMode::HdrIbl,
            source_size: [1024, 512],
            ..Default::default()
        };
        assert!(hdr_ready(&environment));
        environment.sheen_requested = true;
        assert!(!hdr_ready(&environment));
        environment.sheen_energy_ready = true;
        assert!(!hdr_ready(&environment));
        environment.sheen_environment_ready = true;
        assert!(hdr_ready(&environment));
        environment.recorded = false;
        assert!(!hdr_ready(&environment));
    }
}
