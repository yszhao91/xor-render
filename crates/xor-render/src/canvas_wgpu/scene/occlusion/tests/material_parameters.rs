//! 反射完整生产Shader的真实绑定布局；不替代设备执行或可见性oracle。

use crate::canvas_wgpu::scene::{materials::MaterialParameters, pipeline};
use std::mem::{offset_of, size_of};
use wgpu::naga::{self, AddressSpace, ArraySize, ScalarKind, StorageAccess, TypeInner, VectorSize};

fn parse(source: &str) -> naga::Module {
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
    module
}

fn binding(module: &naga::Module, group: u32, binding: u32) -> &naga::GlobalVariable {
    module
        .global_variables
        .iter()
        .find(|(_, global)| global.binding == Some(naga::ResourceBinding { group, binding }))
        .map(|(_, global)| global)
        .expect("完整生产Shader必须保留真实材质绑定")
}

fn check_parameters(module: &naga::Module, handle: naga::Handle<naga::Type>) {
    let ty = &module.types[handle];
    assert_eq!(ty.name.as_deref(), Some("MaterialParams"));
    let TypeInner::Struct { members, span } = &ty.inner else {
        panic!("材质元素必须是CPU对应结构体")
    };
    assert_eq!(size_of::<MaterialParameters>(), 224);
    assert_eq!(*span as usize, size_of::<MaterialParameters>());
    assert_eq!(*span as u64, MaterialParameters::BYTE_SIZE);
    // 直接从实际Rust类型取偏移，不复制一套手写字节布局供两Shader自比较。
    macro_rules! field {
        ($name:ident) => {
            (stringify!($name), offset_of!(MaterialParameters, $name))
        };
    }
    let expected = [
        field!(base_color),
        field!(emissive),
        field!(pbr),
        field!(flags),
        field!(coat),
        field!(specular),
        field!(optics),
        field!(transmission),
        field!(attenuation),
        field!(anisotropy),
        field!(sheen),
        field!(lightmap_atlas),
        field!(coverage),
        field!(named_parameters),
    ];
    assert_eq!(members.len(), expected.len());
    for (member, (name, offset)) in members.iter().zip(expected) {
        assert_eq!(member.name.as_deref(), Some(name));
        assert_eq!(member.offset as usize, offset, "{name}偏移必须沿原CPU ABI");
        let TypeInner::Vector { size, scalar } = &module.types[member.ty].inner else {
            panic!("{name}必须是原四分量数值列")
        };
        assert_eq!(*size, VectorSize::Quad);
        assert_eq!(scalar.width, 4);
        assert_eq!(
            scalar.kind,
            if matches!(name, "coverage" | "named_parameters") {
                ScalarKind::Uint
            } else {
                ScalarKind::Float
            }
        );
    }
}

fn check_storage(module: &naga::Module, global: &naga::GlobalVariable) {
    assert!(matches!(global.space,
        AddressSpace::Storage { access } if access == StorageAccess::LOAD));
    let TypeInner::Array { base, size, stride } = &module.types[global.ty].inner else {
        panic!("Storage材质绑定必须是实际运行时数组")
    };
    assert_eq!(*size, ArraySize::Dynamic);
    assert_eq!(*stride as usize, size_of::<MaterialParameters>());
    check_parameters(module, *base);
}

#[test]
fn selection_material_binding_matches_actual_cpu_stride_and_all_fields() {
    let source = super::super::shader_source::selection();
    let module = parse(&source);
    let global = binding(&module, 0, 4);
    assert_eq!(global.name.as_deref(), Some("materials"));
    check_storage(&module, global);
}

#[test]
fn raster_storage_and_attributes_share_the_actual_cpu_material_layout() {
    for storage in [true, false] {
        let module = parse(&pipeline::shader_source(storage));
        let global = binding(&module, 1, 0);
        assert_eq!(global.name.as_deref(), Some("material_parameters"));
        if storage {
            check_storage(&module, global);
        } else {
            assert_eq!(global.space, AddressSpace::Uniform);
            check_parameters(&module, global.ty);
        }
    }
}
