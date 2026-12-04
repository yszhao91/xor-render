use super::super::super::super::{dispatch::DiffuseDispatch, recipes::RecipeKind};
use super::super::super::{
    access::{AccessRole, InitializationProof, plan_access},
    types::{BatchRange, CandidateProgressSnapshot},
};
use super::super::fixtures::plan;
use crate::AccessMode;

#[test]
fn batch_local_dependencies_keep_original_slab_offsets_and_no_partial_output_fs_reads() {
    let (_, original) = plan(1024, 65_535, DiffuseDispatch::Workgroup64, false);
    let mip = original
        .recipes
        .iter()
        .position(|r| r.kind == RecipeKind::Mips)
        .unwrap();
    let progress = CandidateProgressSnapshot {
        source_rows_completed: 512,
        ..Default::default()
    };
    let same_batch = plan_access(
        &original,
        progress,
        BatchRange::Recipes {
            start: 0,
            end: mip + 1,
        },
    )
    .unwrap();
    assert!(
        same_batch
            .accesses
            .iter()
            .filter(|r| r.role == AccessRole::SourceCube && r.mode == AccessMode::Read)
            .all(|r| r.initialized_by == Some(InitializationProof::EarlierInBatch))
    );
    let start = original.recipes.len() - 1;
    let access = plan_access(
        &original,
        CandidateProgressSnapshot {
            recipe_prefix_completed: start,
            ..progress
        },
        BatchRange::Recipes {
            start,
            end: start + 1,
        },
    )
    .unwrap();
    let slab = access
        .accesses
        .iter()
        .find(|r| r.role == AccessRole::RecipeParameters)
        .unwrap();
    assert_eq!(slab.origin, [start as u32 * 256, 0]);
    assert_eq!(slab.extent, [64, 1]);
    assert_eq!(
        slab.initialized_by,
        Some(InitializationProof::MappedAtCreation)
    );
    assert!(!access.accesses.iter().any(|r| r.role == AccessRole::Dfg));
    assert!(
        access
            .accesses
            .iter()
            .filter(|r| r.mode == AccessMode::Read)
            .all(|r| !matches!(
                r.role,
                AccessRole::Diffuse | AccessRole::Prefilter | AccessRole::Dfg
            ))
    );
}

#[test]
fn prefilter_reads_full_source_mip_chain_and_dfg_writes_only_original_lut_stripe() {
    let (_, original) = plan(4096, 65_535, DiffuseDispatch::Workgroup64, true);
    for kind in [RecipeKind::Prefilter, RecipeKind::Dfg] {
        let start = original
            .recipes
            .iter()
            .position(|r| r.kind == kind)
            .unwrap();
        let progress = CandidateProgressSnapshot {
            source_rows_completed: 2048,
            recipe_prefix_completed: start,
            batch_pending: false,
        };
        let access = plan_access(
            &original,
            progress,
            BatchRange::Recipes {
                start,
                end: start + 1,
            },
        )
        .unwrap();
        let source: Vec<_> = access
            .accesses
            .iter()
            .filter(|r| r.role == AccessRole::SourceCube && r.mode == AccessMode::Read)
            .collect();
        if kind == RecipeKind::Prefilter {
            assert_eq!(source.len(), 11 * 6);
            let (groups, remainder) = source.as_chunks::<6>();
            assert!(remainder.is_empty());
            for (level, items) in groups.iter().enumerate() {
                assert!(
                    items
                        .iter()
                        .all(|r| r.mip == level as u32 && r.extent == [1024 >> level; 2])
                );
            }
        } else {
            assert!(source.is_empty());
            let write = access
                .accesses
                .iter()
                .find(|r| r.mode == AccessMode::Write)
                .unwrap();
            assert_eq!(
                (write.role, write.face, write.origin, write.extent),
                (AccessRole::Dfg, None, [0, 0], [128, 64])
            );
        }
    }
}

#[test]
fn malformed_views_frontiers_tiles_and_slab_are_rejected_with_no_panic() {
    let (_, original) = plan(1024, 65_535, DiffuseDispatch::SerialPixels, true);
    let progress = CandidateProgressSnapshot {
        source_rows_completed: 512,
        ..Default::default()
    };
    let range = BatchRange::Recipes { start: 0, end: 1 };
    assert!(
        plan_access(
            &original,
            CandidateProgressSnapshot {
                batch_pending: true,
                ..progress
            },
            range
        )
        .is_err()
    );
    assert!(
        plan_access(
            &original,
            progress,
            BatchRange::Recipes { start: 1, end: 2 }
        )
        .is_err()
    );
    assert!(
        plan_access(
            &original,
            progress,
            BatchRange::Recipes {
                start: 0,
                end: usize::MAX
            }
        )
        .is_err()
    );
    for field in 0..5 {
        let mut corrupt = original.clone();
        match field {
            0 => corrupt.recipes[0].params.source_layout[2] = 0,
            1 => corrupt.recipes[0].params.extent_face_mip[2] = 6,
            2 => corrupt.recipes[0].groups[0] = u32::MAX,
            3 => corrupt.recipes[0].params.counts_origin[1] = 256,
            4 => corrupt.slab.bytes = 63,
            _ => unreachable!(),
        }
        assert!(plan_access(&corrupt, progress, range).is_err());
    }
}
