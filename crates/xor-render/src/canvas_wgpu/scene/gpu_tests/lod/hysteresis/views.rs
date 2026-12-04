//! 输出槽重排、逻辑ID替换和不明确ID实际base；其余view历史保持独立。
use super::*;

#[test]
#[ignore = "真实GPU：per-view历史槽/非零origin/重排/更名/空重复ID与独立合法view"]
fn public_lod_gpu_hysteresis_logical_views_never_share_previous_levels() {
    let (device, queue) = device(false);
    let assets = fixture::assets();
    let mut renderer = fixture::renderer(&device, &support::scene(5.0), &assets, support::config());
    let a = support::view("a", 0);
    let b = support::view("b", 32);
    let first = support::verify(
        &mut renderer,
        &device,
        &queue,
        &support::scene(5.0),
        std::slice::from_ref(&a),
        &[1],
        "lod-history-view-a-prime",
    );
    let first_token = support::history_row(&first, 0)[4..6].to_vec();
    let second = support::verify(
        &mut renderer,
        &device,
        &queue,
        &support::scene(4.0),
        &[a.clone(), b.clone()],
        &[1, 0],
        "lod-history-view-b-cold",
    );
    assert_eq!(&support::history_row(&second, 0)[4..6], first_token);
    let reversed = support::verify(
        &mut renderer,
        &device,
        &queue,
        &support::scene(4.0),
        &[b.clone(), a.clone()],
        &[0, 1],
        "lod-history-view-reordered",
    );
    assert_eq!(&support::history_row(&reversed, 1)[4..6], first_token);
    let c = support::view("c", 32);
    support::verify(
        &mut renderer,
        &device,
        &queue,
        &support::scene(5.0),
        &[a.clone(), c.clone()],
        &[1, 1],
        "lod-history-two-prime",
    );
    let isolated = support::verify(
        &mut renderer,
        &device,
        &queue,
        &support::scene(4.0),
        &[a.clone(), a, c],
        &[0, 0, 1],
        "lod-history-duplicate-view-base",
    );
    assert_eq!(isolated.params[55], 0);
    assert_eq!(isolated.params[isolated.stride + 55], 0);
    assert_eq!(support::history_row(&isolated, 2)[3], 1);
    support::verify(
        &mut renderer,
        &device,
        &queue,
        &support::scene(4.0),
        &[support::view("", 0), support::view("new-c", 32)],
        &[0, 0],
        "lod-history-empty-and-renamed-base",
    );
}
