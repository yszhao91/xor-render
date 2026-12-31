//! 借已接纳的动态姿态绘制骨骼与关节点，静止时使用同源绑定姿态。
use crate::{
    canvas_scene::{CanvasSceneObject, instance_transform},
    canvas_wgpu::{guides::ink::Drawing, views::FrameView},
};
use rcmg_game::{Vec2, Vec3, Vec4};

impl super::super::SceneRenderer {
    pub(in crate::canvas_wgpu) fn draw_skeleton_guides(
        &self,
        object: &CanvasSceneObject,
        view: &FrameView,
        drawing: &mut Drawing,
    ) -> [usize; 2] {
        let Some(source) = self
            .mesh
            .skinning
            .by_id
            .get(object.id.as_str())
            .and_then(|&index| self.mesh.skinning.actors.get(index))
        else {
            return [0, 0];
        };
        if object.mesh_asset.as_deref() != Some(&source.mesh_key) {
            return [0, 0];
        }
        let pose = self.skinning.pose_for(source);
        let nodes = &pose.source.nodes;
        let mut joints = vec![false; nodes.len()];
        for &index in pose.source.skins.iter().flat_map(|skin| &skin.joints) {
            if let Some(joint) = joints.get_mut(index as usize) {
                *joint = true;
            }
        }
        let transform = instance_transform(object.position, object.rotation_degrees, object.scale);
        let project = |index: usize| {
            let p = pose.palette.get(index)?[3];
            let world = transform * Vec4::new(p[0], p[1], p[2], 1.);
            let [x, y] = view.camera.project(Vec3::new(world.x, world.y, world.z))?;
            Some(Vec2::new(
                x * view.rect.width as f32,
                y * view.rect.height as f32,
            ))
        };
        let mut counts = [0, 0];
        for index in joints
            .iter()
            .enumerate()
            .filter_map(|(i, b)| b.then_some(i))
        {
            let Some(a) = project(index) else { continue };
            let mut parent = nodes[index].parent.map(|i| i as usize);
            while let Some(i) = parent {
                if joints[i] {
                    break;
                }
                parent = nodes[i].parent.map(|i| i as usize);
            }
            if let Some(b) = parent.and_then(project) {
                let d = b - a;
                if d.length_squared() > 16. {
                    counts[0] += 1;
                    let perp = Vec2::new(-d.y, d.x).normalize_or_zero() * 4.;
                    let joint = a + d * 0.30;
                    let tint = [0.75, 0.61, 1., 0.93];
                    for side in [-1., 1.] {
                        drawing.line(a, joint + perp * side, 1.55, tint);
                        drawing.line(joint + perp * side, b, 1.55, tint);
                    }
                }
            }
            counts[1] += 1;
            drawing.circle(a, 4.3, 1.7, [1., 0.80, 0.42, 1.]);
        }
        counts
    }
}
