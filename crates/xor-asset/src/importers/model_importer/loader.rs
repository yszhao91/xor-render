//! 有界来源到完整typed模型的一次冷装配。
use super::*;
mod geometry_budget;
impl ModelImporter {
    pub(super) fn load_captured(
        &self,
        path: &Path,
        settings: &ModelImportSettings,
        root: Option<&Path>,
    ) -> XorResult<(ModelData, crate::import_pipeline::ImportedSourceProof)> {
        settings.validate()?;
        let mut capture = source::CapturedSource::new(path, root, self.limits)?;
        let model = self.assemble(&mut capture, settings, None)?;
        Ok((model, capture.proof()?))
    }

    /// 取得自包含 GLB 的所有权，全程不访问文件。可选范围按原始图像索引排列，
    /// 以整个 GLB 起始字节为零点，左闭右开。与文件来源共用模型导入与预算。
    pub fn load_glb_bytes(
        &self,
        bytes: Vec<u8>,
        settings: &ModelImportSettings,
        image_ranges: Option<&[std::ops::Range<usize>]>,
    ) -> XorResult<ModelData> {
        settings.validate()?;
        let mut capture = source::CapturedSource::glb(bytes, self.limits)?;
        self.assemble(&mut capture, settings, image_ranges)
    }

    fn assemble(
        &self,
        capture: &mut source::CapturedSource,
        settings: &ModelImportSettings,
        image_ranges: Option<&[std::ops::Range<usize>]>,
    ) -> XorResult<ModelData> {
        let parsed = capture.parse()?;
        capture.check_embedded(&parsed, image_ranges)?;
        strict::required_extensions(&parsed.json)?;
        let count = parsed.gltf.document.textures().len();
        let directory_bytes = (count as u64)
            .checked_mul(std::mem::size_of::<gltf::Texture<'_>>() as u64)
            .ok_or_else(source::budget_error)?;
        capture.retain(directory_bytes)?;
        let mut textures = Vec::new();
        textures
            .try_reserve_exact(count)
            .map_err(source::io_error)?;
        textures.extend(parsed.gltf.document.textures());
        material_extensions::validate_definitions(&parsed.json, count)?;
        let occurrences =
            scene::select(&parsed.gltf.document, &parsed.json, settings, self.limits)?;
        let mut used = strict::selected(
            &parsed.gltf.document,
            &parsed.json,
            &occurrences,
            settings,
            &textures,
        )?;
        if settings.dynamic {
            dynamic::buffers(
                &parsed.gltf.document,
                &parsed.json,
                &occurrences,
                &mut used.buffers,
            )?;
        }
        let buffers = capture.buffers(&parsed.gltf, &used.buffers)?;
        let mut materials = material::collect(
            &parsed.gltf.document,
            &parsed.json,
            &used.materials,
            used.default_material,
            &textures,
        )?;
        material::apply_mask_probability(&mut materials, settings)?;
        let mut meshes = Vec::new();
        let mut geometry_bytes = 0u64;
        let source_live = capture
            .captured_bytes()
            .checked_add(directory_bytes)
            .and_then(|n| n.checked_add(buffers.iter().map(|b| b.0.len() as u64).sum::<u64>()))
            .and_then(|n| n.checked_add(parsed.gltf.blob.as_ref().map_or(0, |b| b.len() as u64)))
            .ok_or_else(source::budget_error)?;
        let dynamic_import = if settings.dynamic {
            dynamic::preflight(
                &parsed.gltf.document,
                &occurrences,
                self.limits,
                source_live,
            )?;
            let dynamic = dynamic::load(
                &parsed.gltf.document,
                &parsed.json,
                &occurrences,
                &buffers,
                settings,
                self.limits,
            )?;
            capture.retain(dynamic::working_bytes(&dynamic.scene)?)?;
            Some(dynamic)
        } else {
            None
        };
        let dynamic_bytes = dynamic_import
            .as_ref()
            .map(|d| dynamic::working_bytes(&d.scene))
            .transpose()?
            .unwrap_or(0);
        let mut geometry_limits = self.limits;
        geometry_limits.max_working_bytes = self
            .limits
            .max_working_bytes
            .saturating_sub(source_live)
            .saturating_sub(dynamic_bytes);
        for occurrence in &occurrences.items {
            let mesh = parsed
                .gltf
                .document
                .meshes()
                .nth(occurrence.mesh as usize)
                .ok_or_else(|| XorError::message("模型mesh来源索引无效"))?;
            for input in mesh.primitives() {
                // collect按原索引升序、规范默认槽最后；只借冷目录做对数查找。
                let material_slot = materials
                    .binary_search_by_key(
                        &input.material().index().map_or(u32::MAX, |i| i as u32),
                        |m| m.source_index.unwrap_or(u32::MAX),
                    )
                    .expect("选中材质已收集");
                let material = &materials[material_slot];
                morph::preflight(&input, geometry_limits, &mut geometry_bytes)?;
                primitive::preflight(
                    &input,
                    geometry_limits,
                    &mut geometry_bytes,
                    settings.tangent_policy,
                    input.get(&gltf::Semantic::TexCoords(1)).is_some(),
                )?;
                let skin = if let Some(dynamic) = &dynamic_import {
                    let node = parsed
                        .gltf
                        .document
                        .nodes()
                        .nth(occurrence.node.expect("动态scene节点") as usize)
                        .expect("source节点");
                    let skin = node.skin().map(|s| dynamic.skins[&(s.index() as u32)]);
                    if skin.is_none()
                        && (input.get(&gltf::Semantic::Joints(0)).is_some()
                            || input.get(&gltf::Semantic::Weights(0)).is_some()
                            || input.get(&gltf::Semantic::Joints(1)).is_some()
                            || input.get(&gltf::Semantic::Weights(1)).is_some())
                    {
                        return Err(XorError::message("无skin实例不能含JOINTS/WEIGHTS"));
                    }
                    skin.map(|s| (s, dynamic.scene.skins[s as usize].joints.len()))
                } else {
                    None
                };
                if let Some((_, joints)) = skin {
                    dynamic::skin_preflight(&input, joints, geometry_limits, &mut geometry_bytes)?;
                }
                if settings.dynamic
                    && material
                        .volume
                        .as_ref()
                        .is_some_and(|v| v.parameters.thickness > 0.)
                {
                    return Err(XorError::message(
                        "Unsupported: 动态模型首批不支持正厚度Volume",
                    ));
                }
                let volume_transform = if !settings.dynamic
                    && (settings.preserve_static_metric || material.volume.is_some())
                {
                    glass::metric(occurrence.matrix, material.volume.is_some())?
                } else {
                    None
                };
                if volume_transform.is_some() {
                    geometry_bytes = geometry_bytes
                        .checked_add(72)
                        .ok_or_else(source::budget_error)?;
                    if geometry_bytes > geometry_limits.max_working_bytes {
                        return Err(source::budget_error());
                    }
                }
                let mut local = settings.clone();
                local.scale = 1.0;
                let origin = ModelPrimitiveSource {
                    node: occurrence.node,
                    mesh: occurrence.mesh,
                    primitive: input.index() as u32,
                };
                let mut output = if settings.dynamic {
                    primitive::mesh_data_skinned(
                        mesh.name().unwrap_or("Unnamed"),
                        input.clone(),
                        &buffers,
                        &local,
                        material,
                        skin,
                    )?
                } else {
                    primitive::mesh_data(
                        mesh.name().unwrap_or("Unnamed"),
                        input,
                        &buffers,
                        &local,
                        material,
                    )?
                };
                output.source = origin;
                output.volume_transform = volume_transform;
                if !settings.dynamic {
                    transform::bake(&mut output, occurrence.matrix)?;
                }
                meshes.push(output);
            }
        }
        let retained_geometry = geometry_budget::retained(&meshes, self.limits)?;
        capture.retain(retained_geometry)?;
        let images = images::collect(
            self,
            capture,
            &parsed,
            &buffers,
            &materials,
            settings,
            (
                retained_geometry,
                directory_bytes,
                dynamic_bytes,
                dynamic_import
                    .as_ref()
                    .map(|d| dynamic::wire::byte_len(&d.scene))
                    .transpose()?
                    .unwrap_or(0),
            ),
        )?;
        let model = ModelData {
            meshes,
            materials,
            source_kind: occurrences.kind,
            selected_scene: occurrences.scene,
            source_material_count: parsed.gltf.document.materials().len() as u32,
            images,
            dynamic_scene: dynamic_import.map(|d| d.scene),
        };
        payload::validate(&model, self.limits)?;
        Ok(model)
    }
}
