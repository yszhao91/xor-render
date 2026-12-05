//! 有限view激活头借同一冷Arc；程序需求按摘要迭代，不构造每帧集合副本。
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::canvas_wgpu) enum AuthorRasterRole {
    Direct,
    Visible,
    Transparent,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::canvas_wgpu) struct AuthorVariantKey {
    pub family: usize,
    pub program: [u8; 32],
    pub controlled: bool,
    pub raster: u8,
    pub role: AuthorRasterRole,
}
#[derive(Clone)]
pub(in crate::canvas_wgpu) struct AuthorSceneDemand {
    pub active: bool,
    pub directory: Option<Arc<AuthorProgramDirectory>>,
    pub(super) source: Option<Arc<AuthorMeshPrograms>>,
    pub families: [bool; 512],
    pub(super) profiles: u8,
    pub(super) wind_only: bool,
}
impl Default for AuthorSceneDemand {
    fn default() -> Self {
        Self {
            active: false,
            directory: None,
            source: None,
            families: [false; 512],
            profiles: 0,
            wind_only: false,
        }
    }
}
impl AuthorSceneDemand {
    /// 影子只看冷投射使用指纹；不复制主图family/profile头，也不扫描目录。
    pub(in crate::canvas_wgpu::scene) fn shadow_snapshot(&self) -> [u8; 32] {
        self.source
            .as_ref()
            .map_or([0; 32], |source| source.usage_digest)
    }
    pub(in crate::canvas_wgpu::scene) fn from_mesh(
        mesh: &SceneMesh,
        views: &FrameViewsPlan,
        actual: super::super::super::pipeline::MainLayerDemand,
    ) -> Self {
        mesh.author_programs.as_ref().map_or_else(
            || Self {
                active: !views.views().is_empty(),
                ..Self::default()
            },
            |source| source.demand(views, actual),
        )
    }
    /// 返回粗group及真实槽mask；运行时只借冷目录，不为每帧分配集合。
    pub(in crate::canvas_wgpu::scene) fn programs(
        &self,
    ) -> impl Iterator<Item = (AuthorVariantKey, &Arc<CompiledMaterialProgram>, u8, u8)> {
        self.selected(false)
    }
    pub(in crate::canvas_wgpu::scene) fn surface_programs(
        &self,
    ) -> impl Iterator<Item = (AuthorVariantKey, &Arc<CompiledMaterialProgram>, u8, u8)> {
        self.selected(true)
    }
    /// 投射物可位于主相机之外，按投射批次自身的静态/风动资格提供冷需求。
    pub(in crate::canvas_wgpu::scene) fn shadow_programs(
        &self,
    ) -> impl Iterator<Item = (&Arc<CompiledMaterialProgram>, u8, bool)> {
        self.source.iter().flat_map(|source| {
            source.uses.iter().flat_map(move |usage| {
                usage
                    .shadow_raster
                    .into_iter()
                    .enumerate()
                    .filter(|(_, raster)| *raster != 0)
                    .map(move |(wind, raster)| {
                        (
                            source
                                .directory
                                .get(&usage.program)
                                .expect("投射程序来自同一冷目录"),
                            raster,
                            wind != 0,
                        )
                    })
            })
        })
    }
    fn selected(
        &self,
        surface: bool,
    ) -> impl Iterator<Item = (AuthorVariantKey, &Arc<CompiledMaterialProgram>, u8, u8)> {
        self.families
            .iter()
            .enumerate()
            .filter(|(_, active)| **active)
            .flat_map(move |(family, _)| {
                self.source.iter().flat_map(move |source| {
                    source
                        .uses_for(family & 399)
                        .iter()
                        .filter_map(move |usage| {
                            let project = |masks: [u8; 2]| {
                                (0..2)
                                    .filter(|i| self.profiles & (1 << i) != 0)
                                    .fold(0, |mask, i| mask | masks[i])
                            };
                            let masks = if surface {
                                if self.wind_only {
                                    usage.wind_surface
                                } else {
                                    usage.static_surface
                                }
                            } else {
                                usage.raster
                            };
                            let mask = project(masks);
                            let transparent = if surface {
                                0
                            } else {
                                project(usage.transparent)
                            };
                            (mask != 0 || transparent != 0).then(|| {
                                (
                                    AuthorVariantKey {
                                        family,
                                        program: usage.program,
                                        controlled: usage.controlled,
                                        raster: 0,
                                        role: AuthorRasterRole::Direct,
                                    },
                                    source
                                        .directory
                                        .get(&usage.program)
                                        .expect("冷需求必须来自同目录"),
                                    mask,
                                    transparent,
                                )
                            })
                        })
                })
            })
    }
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_programs(
        input: impl IntoIterator<Item = (AuthorVariantKey, Arc<CompiledMaterialProgram>)>,
    ) -> Self {
        let input = input.into_iter().collect::<Vec<_>>();
        let directory =
            AuthorProgramDirectory::from_programs(input.iter().map(|(_, p)| p.clone())).unwrap();
        let mut uses = input
            .iter()
            .map(|(key, _)| ProgramUse {
                family: key.family & 399,
                program: key.program,
                controlled: key.controlled,
                profiles: 3,
                raster: [1 << key.raster; 2],
                transparent: [0; 2],
                static_surface: [1 << key.raster; 2],
                wind_surface: [1 << key.raster; 2],
                shadow_raster: [0; 2],
            })
            .collect::<Vec<_>>();
        uses.sort_unstable();
        uses.dedup();
        let mut families = [false; 512];
        for (key, _) in &input {
            families[key.family] = true;
        }
        let source = Arc::new(AuthorMeshPrograms {
            directory: directory.clone(),
            usage_digest: AuthorMeshPrograms::digest(&uses),
            uses,
        });
        Self {
            active: true,
            directory: Some(directory),
            source: Some(source),
            families,
            profiles: 3,
            ..Self::default()
        }
    }
    /// 冷一次内容指纹；GPU缓存不持目录Arc/Weak，目录票据随真实mesh退役。
    pub(in crate::canvas_wgpu::scene) fn snapshot(&self) -> ([u8; 32], [bool; 512], u8, bool) {
        (
            self.source
                .as_ref()
                .map_or([0; 32], |source| source.usage_digest),
            self.families,
            self.profiles,
            self.wind_only,
        )
    }
    pub(in crate::canvas_wgpu::scene) fn matches_snapshot(
        &self,
        old: &([u8; 32], [bool; 512], u8, bool),
    ) -> bool {
        self.snapshot() == *old
    }
    pub(in crate::canvas_wgpu::scene) fn wind_surface(&self) -> Self {
        Self {
            wind_only: true,
            ..self.clone()
        }
    }
}
