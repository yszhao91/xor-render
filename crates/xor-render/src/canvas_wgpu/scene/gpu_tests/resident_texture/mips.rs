//! NPOT完整链按实际mip收费，和256B行暂存/真实生产采样分别验证。
use super::{support::*, *};

#[test]
#[ignore = "真实GPU：37×19全6mip容量3648+bank268，真实各mip字节与FS图像一致"]
fn npot_full_mips_charge_texels_and_preserve_real_source_bytes() {
    let (device, queue) = device(false);
    let scene = fixtures::scene();
    let assets = fixtures::assets([180, 30, 20, 255], 1, [37, 19], true);
    assert_eq!(fixtures::cost(&assets.textures[0]), 3648);
    assert_eq!(fixtures::padded(&assets.textures[0]), 9216);
    let mut renderer = make(&device, &scene, &assets, 3916);
    let actual = draw(&mut renderer, &device, &queue);
    compare(
        "resident-npot-six-mips",
        &actual,
        &scene,
        &assets,
        &device,
        &queue,
    );
    assert_eq!(texture_upload_bytes(&renderer), 9216);
    assert_current(&renderer, 3648, 5, 10);
    let texture = owner(&renderer, "paint");
    raw::assert_asset(
        &texture,
        &assets.textures[0],
        &device,
        &queue,
        "resident-npot",
    );
    settle(&mut renderer, &device);
    assert_eq!(renderer.scene.resident_texture_budget.used_bytes(), 3916);
    let stable = draw(&mut renderer, &device, &queue);
    frame::compare("resident-npot-stable", &stable, &actual);
    assert_eq!(texture_upload_bytes(&renderer), 0);
    assert_eq!(renderer.diagnostics().material_bind_groups_created, 0);
    settle(&mut renderer, &device);
    drop(texture);
}
