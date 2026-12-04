//! 所有前端/Surface适配共用此Naga解析及验证实现，不在业务层复制能力或校验算法。

pub(crate) fn parse(
    source: &str,
    capabilities: naga::valid::Capabilities,
) -> Result<naga::Module, naga::front::wgsl::ParseError> {
    let mut options = naga::front::wgsl::Options::new();
    options.capabilities = capabilities;
    naga::front::wgsl::Frontend::new_with_options(options).parse(source)
}

pub(crate) fn validate(
    module: &naga::Module,
    capabilities: naga::valid::Capabilities,
) -> Result<naga::valid::ModuleInfo, Box<naga::WithSpan<naga::valid::ValidationError>>> {
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), capabilities)
        .validate(module)
        .map_err(Box::new)
}
