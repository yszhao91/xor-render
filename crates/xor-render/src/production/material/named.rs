//! Renderer只选择真实程序接口；Set/Reset与继承算法由xor-xsl统一解析。
use xor_xsl::{MaterialParameterBindings as Bindings, MaterialParameterOverrides as Overrides};
pub(crate) fn resolve(
    program: Option<&xor_asset::CompiledMaterialProgram>,
    parent: Option<&Bindings>,
    overrides: &Overrides,
) -> Result<Bindings, String> {
    let Some(interface) = program.and_then(|p| p.parameter_interface()) else {
        return Bindings::resolve(
            &xor_xsl::MaterialParameterInterface::default(),
            parent,
            overrides,
        )
        .map_err(|e| e.to_string());
    };
    Bindings::resolve(interface, parent, overrides).map_err(|e| e.to_string())
}
