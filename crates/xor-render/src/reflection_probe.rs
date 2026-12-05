use rcmg_game::Vec3;

/// 反射探针类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeType {
    /// 实时捕获
    Realtime,
    /// 烘焙
    Baked,
}

/// 反射探针形状
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeShape {
    /// 球形
    Sphere,
    /// 盒形
    Box,
}

/// 立方体贴图句柄
pub type CubemapHandle = u64;

/// 反射探针
#[derive(Debug, Clone)]
pub struct ReflectionProbe {
    /// 探针位置
    position: Vec3,
    /// 探针形状
    shape: ProbeShape,
    /// 影响半径（球形）或尺寸（盒形）
    size: Vec3,
    /// 立方体贴图
    cubemap: Option<CubemapHandle>,
    /// 探针类型
    probe_type: ProbeType,
    /// 强度
    intensity: f32,
    /// 是否启用视差校正
    parallax_correction: bool,
}

impl ReflectionProbe {
    /// 创建新的反射探针
    pub fn new(position: Vec3, shape: ProbeShape) -> Self {
        Self {
            position,
            shape,
            size: Vec3::ONE * 10.0,
            cubemap: None,
            probe_type: ProbeType::Baked,
            intensity: 1.0,
            parallax_correction: true,
        }
    }

    /// 设置尺寸
    pub fn with_size(mut self, size: Vec3) -> Self {
        self.size = size;
        self
    }

    /// 设置立方体贴图
    pub fn with_cubemap(mut self, cubemap: CubemapHandle) -> Self {
        self.cubemap = Some(cubemap);
        self
    }

    /// 设置探针类型
    pub fn with_type(mut self, probe_type: ProbeType) -> Self {
        self.probe_type = probe_type;
        self
    }

    /// 设置强度
    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity.max(0.0);
        self
    }

    /// 设置视差校正
    pub fn with_parallax_correction(mut self, enabled: bool) -> Self {
        self.parallax_correction = enabled;
        self
    }

    /// 获取位置
    pub fn position(&self) -> Vec3 {
        self.position
    }

    /// 获取形状
    pub fn shape(&self) -> ProbeShape {
        self.shape
    }

    /// 获取尺寸
    pub fn size(&self) -> Vec3 {
        self.size
    }

    /// 获取强度
    pub fn intensity(&self) -> f32 {
        self.intensity
    }

    /// 计算点到探针的影响权重
    pub fn calculate_weight(&self, point: Vec3) -> f32 {
        match self.shape {
            ProbeShape::Sphere => {
                let distance = (point - self.position).length();
                let radius = self.size.x;
                if distance > radius {
                    0.0
                } else {
                    (1.0 - distance / radius).max(0.0) * self.intensity
                }
            }
            ProbeShape::Box => {
                let local = point - self.position;
                let half_size = self.size * 0.5;

                if local.x.abs() > half_size.x
                    || local.y.abs() > half_size.y
                    || local.z.abs() > half_size.z
                {
                    0.0
                } else {
                    // 计算到边界的距离
                    let dx = (half_size.x - local.x.abs()) / half_size.x;
                    let dy = (half_size.y - local.y.abs()) / half_size.y;
                    let dz = (half_size.z - local.z.abs()) / half_size.z;
                    dx.min(dy).min(dz) * self.intensity
                }
            }
        }
    }

    /// 应用视差校正
    pub fn apply_parallax_correction(&self, view_dir: Vec3, point: Vec3) -> Vec3 {
        if !self.parallax_correction {
            return view_dir;
        }

        match self.shape {
            ProbeShape::Sphere => {
                // 球形视差校正
                let to_probe = self.position - point;
                let radius = self.size.x;
                view_dir + to_probe.normalize() * (to_probe.length() / radius)
            }
            ProbeShape::Box => {
                // 盒形视差校正
                let local = point - self.position;
                let half_size = self.size * 0.5;

                // 计算光线与盒子的交点
                let inv_dir = Vec3::new(
                    if view_dir.x != 0.0 {
                        1.0 / view_dir.x
                    } else {
                        f32::MAX
                    },
                    if view_dir.y != 0.0 {
                        1.0 / view_dir.y
                    } else {
                        f32::MAX
                    },
                    if view_dir.z != 0.0 {
                        1.0 / view_dir.z
                    } else {
                        f32::MAX
                    },
                );

                let t1 = (half_size - local) * inv_dir;
                let t2 = (-half_size - local) * inv_dir;

                let t_min = t1.min(t2);

                let t = t_min.max_element().max(0.0);
                let intersection = local + view_dir * t;

                (intersection - local).normalize()
            }
        }
    }

    /// 是否包含点
    pub fn contains_point(&self, point: Vec3) -> bool {
        self.calculate_weight(point) > 0.0
    }
}

/// 探针混合器
pub struct ProbeBlender {
    probes: Vec<ReflectionProbe>,
}

impl ProbeBlender {
    pub fn new() -> Self {
        Self { probes: Vec::new() }
    }

    pub fn add_probe(&mut self, probe: ReflectionProbe) {
        self.probes.push(probe);
    }

    pub fn clear(&mut self) {
        self.probes.clear();
    }

    pub fn probe_count(&self) -> usize {
        self.probes.len()
    }

    /// 计算点的混合权重
    pub fn calculate_blend_weights(&self, point: Vec3) -> Vec<(usize, f32)> {
        let mut weights: Vec<(usize, f32)> = self
            .probes
            .iter()
            .enumerate()
            .map(|(i, probe)| (i, probe.calculate_weight(point)))
            .filter(|(_, w)| *w > 0.0)
            .collect();

        // 归一化权重
        let total: f32 = weights.iter().map(|(_, w)| w).sum();
        if total > 0.0 {
            for (_, w) in &mut weights {
                *w /= total;
            }
        }

        weights
    }

    /// 获取最近的探针
    pub fn get_nearest_probe(&self, point: Vec3) -> Option<&ReflectionProbe> {
        self.probes.iter().max_by(|a, b| {
            let wa = a.calculate_weight(point);
            let wb = b.calculate_weight(point);
            wa.partial_cmp(&wb).unwrap()
        })
    }
}

impl Default for ProbeBlender {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
