use super::super::super::super::{dispatch::DiffuseDispatch, recipes::RecipeKind};
use super::super::super::{
    access::{AccessRole, InitializationProof, plan_access},
    types::{BatchRange, CandidateProgressSnapshot},
};
use super::super::fixtures::plan;
use crate::AccessMode;

#[test]
fn source_access_keeps_absolute_rows_and_compute_rejects_incomplete_source() {
    let (_, original) = plan(4096, 65_535, DiffuseDispatch::Workgroup64, true);
    let progress = CandidateProgressSnapshot {
        source_rows_completed: 256,
        ..Default::default()
    };
    let access = plan_access(
        &original,
        progress,
        BatchRange::SourceRows {
            origin_y: 256,
            row_count: 256,
        },
    )
    .unwrap();
    assert_eq!(access.accesses.len(), 1);
    let write = &access.accesses[0];
    assert_eq!(
        (write.role, write.mode),
        (AccessRole::Panorama, AccessMode::Write)
    );
    assert_eq!(write.origin, [0, 256]);
    assert_eq!(write.extent, [4096, 256]);
    assert_eq!(write.initialized_by, None);
    assert_eq!(write.recipe_index, None);
    assert!(
        plan_access(
            &original,
            progress,
            BatchRange::Recipes { start: 0, end: 1 }
        )
        .is_err()
    );
    assert!(
        plan_access(
            &original,
            progress,
            BatchRange::SourceRows {
                origin_y: 0,
                row_count: 256
            }
        )
        .is_err()
    );
    assert!(
        plan_access(
            &original,
            progress,
            BatchRange::SourceRows {
                origin_y: 256,
                row_count: u32::MAX
            }
        )
        .is_err()
    );
}

#[test]
fn mip_filter_requires_all_six_faces_and_rejects_missing_overlapping_and_holey_prefix() {
    for groups in [31, 65_535] {
        let (_, original) = plan(1024, groups, DiffuseDispatch::SerialPixels, true);
        let first_mip = original
            .recipes
            .iter()
            .position(|r| r.kind == RecipeKind::Mips)
            .unwrap();
        let progress = CandidateProgressSnapshot {
            source_rows_completed: 512,
            recipe_prefix_completed: first_mip,
            batch_pending: false,
        };
        let valid = plan_access(
            &original,
            progress,
            BatchRange::Recipes {
                start: first_mip,
                end: first_mip + 1,
            },
        )
        .unwrap();
        let reads: Vec<_> = valid
            .accesses
            .iter()
            .filter(|r| r.role == AccessRole::SourceCube && r.mode == AccessMode::Read)
            .collect();
        assert_eq!(
            reads.iter().map(|r| r.face.unwrap()).collect::<Vec<_>>(),
            [0, 1, 2, 3, 4, 5]
        );
        assert!(reads.iter().all(|r| r.mip == 0
            && r.extent == [256; 2]
            && r.initialized_by == Some(InitializationProof::CompletedPrefix)));
        let mut missing = original.clone();
        missing.recipes.remove(first_mip - 1);
        let start = first_mip - 1;
        assert!(
            plan_access(
                &missing,
                CandidateProgressSnapshot {
                    recipe_prefix_completed: start,
                    ..progress
                },
                BatchRange::Recipes {
                    start,
                    end: start + 1
                }
            )
            .is_err()
        );
        let mut duplicate = original.clone();
        duplicate.recipes[1] = duplicate.recipes[0].clone();
        assert!(
            plan_access(
                &duplicate,
                progress,
                BatchRange::Recipes {
                    start: first_mip,
                    end: first_mip + 1
                }
            )
            .is_err()
        );
    }
}

#[test]
fn projection_and_diffuse_require_actual_two_complete_six_face_grids() {
    for mode in [DiffuseDispatch::SerialPixels, DiffuseDispatch::Workgroup64] {
        let (_, original) = plan(4096, 65_535, mode, true);
        let projection = original
            .recipes
            .iter()
            .position(|r| r.kind == RecipeKind::Projection)
            .unwrap();
        let diffuse = original
            .recipes
            .iter()
            .position(|r| r.kind == RecipeKind::Diffuse)
            .unwrap();
        let progress = CandidateProgressSnapshot {
            source_rows_completed: 2048,
            recipe_prefix_completed: projection,
            batch_pending: false,
        };
        let first = plan_access(
            &original,
            progress,
            BatchRange::Recipes {
                start: projection,
                end: projection + 1,
            },
        )
        .unwrap();
        let read = first
            .accesses
            .iter()
            .find(|r| r.role == AccessRole::SourceCube)
            .unwrap();
        assert_eq!((read.mip, read.face, read.extent), (5, Some(0), [32; 2]));
        let mut write_roles: Vec<_> = first
            .accesses
            .iter()
            .filter(|r| r.mode == AccessMode::Write)
            .map(|r| r.role)
            .collect();
        write_roles.sort();
        assert_eq!(
            write_roles,
            [
                AccessRole::ProjectionRadiance,
                AccessRole::ProjectionDirections
            ]
        );
        let progress = CandidateProgressSnapshot {
            recipe_prefix_completed: diffuse,
            ..progress
        };
        let first = plan_access(
            &original,
            progress,
            BatchRange::Recipes {
                start: diffuse,
                end: diffuse + 1,
            },
        )
        .unwrap();
        for role in [
            AccessRole::ProjectionRadiance,
            AccessRole::ProjectionDirections,
        ] {
            let reads: Vec<_> = first
                .accesses
                .iter()
                .filter(|r| r.role == role && r.mode == AccessMode::Read)
                .collect();
            assert_eq!(reads.len(), 6);
            assert!(
                reads
                    .iter()
                    .all(|r| r.initialized_by == Some(InitializationProof::CompletedPrefix))
            );
        }
        let write = first
            .accesses
            .iter()
            .find(|r| r.role == AccessRole::Diffuse)
            .unwrap();
        assert_eq!((write.origin, write.extent), ([0, 0], [32, 16]));
        let mut missing_grid = original.clone();
        missing_grid.recipes.remove(diffuse - 1);
        let start = diffuse - 1;
        assert!(
            plan_access(
                &missing_grid,
                CandidateProgressSnapshot {
                    recipe_prefix_completed: start,
                    ..progress
                },
                BatchRange::Recipes {
                    start,
                    end: start + 1
                }
            )
            .is_err()
        );
    }
}
