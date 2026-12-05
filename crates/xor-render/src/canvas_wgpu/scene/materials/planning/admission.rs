//! 降级材质Uniform与共享288B采样内容一次准入；任一失败不发布部分目录。
use super::*;
impl MaterialBindingPlan {
    #[cfg(test)]
    pub(super) fn admit(
        needed: HashSet<MaterialBindingKey>,
        storage: bool,
        force_rebuild: bool,
        budget: &ResourceBudget,
    ) -> Result<Self, CanvasRenderError> {
        Self::admit_with_sampling(
            needed,
            HashMap::new(),
            HashMap::new(),
            storage,
            force_rebuild,
            budget,
        )
    }

    pub(super) fn admit_with_sampling(
        needed: HashSet<MaterialBindingKey>,
        sampling_keys: HashMap<MaterialBindingKey, SamplingKey>,
        reused: HashMap<SamplingKey, Arc<SamplingOwner>>,
        storage: bool,
        force_rebuild: bool,
        budget: &ResourceBudget,
    ) -> Result<Self, CanvasRenderError> {
        let unique = sampling_keys.values().copied().collect::<HashSet<_>>();
        let sampling_bytes = u64::try_from(
            unique
                .iter()
                .filter(|key| !reused.contains_key(key))
                .count(),
        )
        .ok()
        .and_then(|count| count.checked_mul(288));
        let bytes = u64::try_from(needed.len())
            .ok()
            .and_then(|count| {
                count.checked_mul(
                    crate::canvas_wgpu::scene::materials::MaterialParameters::BYTE_SIZE,
                )
            })
            .and_then(|bytes| bytes.checked_add(sampling_bytes?))
            .ok_or_else(|| budget_error(ResourceBudgetError::ArithmeticOverflow, 0))?;
        let mut reservation = budget
            .reserve(bytes)
            .map_err(|error| budget_error(error, bytes))?;
        let mut uniforms = HashMap::with_capacity(needed.len());
        for key in needed {
            let lease = reservation
                .lease(crate::canvas_wgpu::scene::materials::MaterialParameters::BYTE_SIZE)
                .map_err(|error| budget_error(error, bytes))?;
            uniforms.insert(key, lease);
        }
        let mut layout = unique.iter().map(|key| key.signature()).collect::<Vec<_>>();
        layout.sort_unstable();
        let sampling_layout = Arc::from(layout);
        let mut sampling = HashMap::with_capacity(unique.len());
        for key in unique {
            let admission = if let Some(owner) = reused.get(&key) {
                SamplingAdmission::Ready(owner.clone())
            } else {
                SamplingAdmission::Reserved(Some(
                    reservation
                        .lease(288)
                        .map_err(|error| budget_error(error, bytes))?,
                ))
            };
            sampling.insert(key, admission);
        }
        debug_assert_eq!(reservation.remaining_bytes(), 0);
        Ok(Self {
            named: None,
            controls: Default::default(),
            control_owners: Default::default(),
            normals: Default::default(),
            normal_owners: Default::default(),
            storage,
            force_rebuild,
            uniforms,
            sampling_keys,
            sampling,
            sampling_layout,
            coating: Default::default(),
            specular: Default::default(),
            glass: Default::default(),
            layers: Default::default(),
        })
    }
}
