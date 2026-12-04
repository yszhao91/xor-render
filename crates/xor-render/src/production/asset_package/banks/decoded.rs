use super::super::{RenderAssetPackageError as Error, io::vector};
use super::{BlobKind, BlobRecord};
use crate::production::RenderMeshVertex;
use std::sync::Arc;
enum Bank {
    TerrainControl(Arc<xor_asset::TerrainControlPayload>),
    Heightfield(Arc<xor_asset::HeightfieldPayload>),
    Vertex(Arc<[RenderMeshVertex]>),
    Index(Arc<[u32]>),
    Bytes(Arc<[u8]>),
    Uv1(Arc<[[f32; 2]]>),
    NormalMoments(Arc<xor_asset::NormalMomentChain>),
    Environment(Option<xor_asset::EnvironmentPayload>),
    Lightmap(Option<xor_asset::LightmapPayload>),
    Animation(Arc<crate::production::RenderMeshAnimation>),
}
pub(in crate::production::asset_package) struct DecodedBanks {
    banks: Vec<Bank>,
}
impl DecodedBanks {
    /// 每个lightmap银行只消费一次，alias共享完整prepared来源。
    pub fn take_lightmap(&mut self, id: u32) -> Result<xor_asset::LightmapPayload, Error> {
        match self.banks.get_mut(id as usize) {
            Some(Bank::Lightmap(p)) => p
                .take()
                .ok_or_else(|| Error::invalid("光照图", "", "源已消费")),
            _ => Err(Error::invalid("光照图", "", "bank类型错误")),
        }
    }
    /// 每实际bank只消费原payload一次，后续alias由Render共享source复用。
    pub fn take_environment(&mut self, id: u32) -> Result<xor_asset::EnvironmentPayload, Error> {
        match self.banks.get_mut(id as usize) {
            Some(Bank::Environment(payload)) => payload
                .take()
                .ok_or_else(|| Error::invalid("环境", "", "源已消费")),
            _ => Err(Error::invalid("环境", "", "非环境引用")),
        }
    }
    pub(in crate::production::asset_package) fn heightfield(
        &self,
        id: u32,
    ) -> Result<Arc<xor_asset::HeightfieldPayload>, Error> {
        match self.banks.get(id as usize) {
            Some(Bank::Heightfield(p)) => Ok(p.clone()),
            _ => Err(Error::invalid("高度源", "", "银行类型错误")),
        }
    }
    pub(in crate::production::asset_package) fn terrain_control(
        &self,
        id: u32,
    ) -> Result<Arc<xor_asset::TerrainControlPayload>, Error> {
        match self.banks.get(id as usize) {
            Some(Bank::TerrainControl(p)) => Ok(p.clone()),
            _ => Err(Error::invalid("控制源", "", "银行类型错误")),
        }
    }
    pub fn animation(&self, id: u32) -> Result<Arc<crate::production::RenderMeshAnimation>, Error> {
        match self.banks.get(id as usize) {
            Some(Bank::Animation(value)) => Ok(Arc::clone(value)),
            _ => Err(Error::invalid("动画bank", "", "非动态引用")),
        }
    }
    pub fn vertex(&self, id: u32) -> Result<Arc<[RenderMeshVertex]>, Error> {
        match self.banks.get(id as usize) {
            Some(Bank::Vertex(v)) => Ok(Arc::clone(v)),
            _ => Err(Error::invalid("bank", "", "非顶点引用")),
        }
    }
    pub fn index(&self, id: u32) -> Result<Arc<[u32]>, Error> {
        match self.banks.get(id as usize) {
            Some(Bank::Index(v)) => Ok(Arc::clone(v)),
            _ => Err(Error::invalid("bank", "", "非索引引用")),
        }
    }
    pub fn uv1(&self, id: u32) -> Result<Arc<[[f32; 2]]>, Error> {
        match self.banks.get(id as usize) {
            Some(Bank::Uv1(v)) => Ok(v.clone()),
            _ => Err(Error::invalid("bank", "", "非UV1引用")),
        }
    }
    pub fn normal_moments(&self, id: u32) -> Result<Arc<xor_asset::NormalMomentChain>, Error> {
        match self.banks.get(id as usize) {
            Some(Bank::NormalMoments(v)) => Ok(v.clone()),
            _ => Err(Error::invalid("bank", "", "非法线矩引用")),
        }
    }
    pub fn bytes(&self, id: u32) -> Result<Arc<[u8]>, Error> {
        match self.banks.get(id as usize) {
            Some(Bank::Bytes(v)) => Ok(Arc::clone(v)),
            _ => Err(Error::invalid("bank", "", "非像素引用")),
        }
    }
}

#[path = "decoded/creation.rs"]
mod creation;
