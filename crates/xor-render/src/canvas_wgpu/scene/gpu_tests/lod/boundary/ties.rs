use super::*;

#[test]
#[ignore = "真实GPU：合法逐槽equal-zero误差双粗层稳定coarsest tie、双clipped view和人工混层Color/HDR"]
fn public_multisubmesh_zero_error_ties_keep_source_order_in_both_views() {
    let (device, queue) = device(false);
    let case = fixtures::CASES[0];
    let assets = fixtures::assets(case, true);
    oracle::geometry(&assets);
    let requests = fixture::views();
    let mut renderer = fixture::renderer(
        &device,
        &fixtures::scene(case, false),
        &assets,
        fixture::config(),
    );
    let mut previous = None;
    for iteration in 0..2 {
        let label = format!("lod-boundary-ties-frame{iteration}");
        let actual = capture::draw(&mut renderer, &device, &queue, &requests);
        capture::save(&format!("{label}-before-gates"), &actual);
        let facts = capture::facts(&renderer, &device, &queue, &format!("{label}-facts"));
        for view in 0..2 {
            oracle::routes(&facts, view, 3);
        }
        let expected = fixtures::reference(
            &device,
            &queue,
            case,
            &assets,
            &requests,
            CanvasDisplayStyle::Shaded,
        );
        capture::full_equal(&label, &actual, &expected);
        oracle::colors(&actual);
        let current = (facts.selected, facts.args);
        if let Some(previous) = &previous {
            assert_eq!(&current, previous);
        }
        previous = Some(current);
    }
}
