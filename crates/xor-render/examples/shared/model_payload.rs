//! 两端共用的示例模型输入/解码预算；不改变引擎其它消费者的上限。
pub fn limits() -> xor_asset::importers::model_importer::ModelImportLimits {
    xor_asset::importers::model_importer::ModelImportLimits {
        max_source_bytes: 64 << 20,
        max_output_bytes: 64 << 20,
        max_json_bytes: 4 << 20,
        max_records: 8192,
        max_working_bytes: 256 << 20,
        ..Default::default()
    }
}
