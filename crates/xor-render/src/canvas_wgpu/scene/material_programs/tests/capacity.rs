//! 摘要目录没有固定程序数上限，PSO票据仍按实际存活候选与读者联合收费。
use super::*;

#[test]
fn author_directory_is_sorted_deduplicated_borrowed_and_not_selector_bounded() {
    let a = constant(0.125);
    let b = constant(0.25);
    let forward = AuthorProgramDirectory::from_programs([a.clone(), b.clone(), a.clone()]).unwrap();
    let reverse = AuthorProgramDirectory::from_programs([b.clone(), a.clone()]).unwrap();
    assert_eq!(forward.digest(), reverse.digest());
    assert_eq!(forward.programs().len(), 2);
    assert!(Arc::ptr_eq(forward.get(&a.digest()).unwrap(), &a));
    assert!(Arc::ptr_eq(reverse.get(&b.digest()).unwrap(), &b));
    assert!(forward.get(&constant(0.9).digest()).is_none());
    assert!(forward
        .programs()
        .windows(2)
        .all(|p| p[0].digest() < p[1].digest()));
    for count in [17, 24, 64] {
        let programs = (0..count)
            .map(|i| constant(i as f32 / 128.))
            .collect::<Vec<_>>();
        let directory = AuthorProgramDirectory::from_programs(programs.iter().cloned()).unwrap();
        assert_eq!(directory.programs().len(), count);
        for program in &programs {
            assert!(Arc::ptr_eq(
                directory.get(&program.digest()).unwrap(),
                program
            ));
        }
        let reversed = AuthorProgramDirectory::from_programs(programs.into_iter().rev()).unwrap();
        assert_eq!(directory.digest(), reversed.digest());
        assert!(
            directory.capacity_bytes()
                >= (std::mem::size_of::<AuthorProgramDirectory>()
                    + 2 * std::mem::size_of::<usize>()
                    + count * std::mem::size_of::<Arc<xor_asset::CompiledMaterialProgram>>())
                    as u64
        );
    }
    let empty = AuthorProgramDirectory::from_programs([]).unwrap();
    assert!(empty.is_empty());
    assert!(empty.get(&a.digest()).is_none());
    assert_eq!(
        empty.capacity_bytes(),
        (std::mem::size_of::<AuthorProgramDirectory>() + 2 * std::mem::size_of::<usize>()) as u64
    );
}

#[test]
fn live_program_capacity_preserves_joint_candidate_and_encoded_reader_lifetimes() {
    let counter = ProgramCounter::default();
    let old = Arc::new(counter.reserve(8, 16, 40).unwrap());
    let encoded_reader = old.clone();
    let candidate = counter.reserve(8, 16, 40).unwrap();
    assert_eq!(counter.live(), 32);
    assert!(counter.reserve(8, 1, 40).is_err());
    drop(old);
    assert_eq!(counter.live(), 32, "旧编码读者不提前退款");
    drop(candidate);
    assert_eq!(counter.live(), 16, "失败/取消候选独立退款");
    drop(encoded_reader);
    assert_eq!(counter.live(), 0);
    assert!(
        counter.reserve(u32::MAX, 1, u32::MAX).is_err(),
        "算术溢出不得准入"
    );
    let exact = counter.reserve(8, 32, 40).unwrap();
    assert_eq!(exact.count(), 32);
    drop(exact);
    assert_eq!(counter.live(), 0);
}

#[test]
fn directory_requires_a_true_finite_upper_bound_and_never_grows_past_it() {
    let program = constant(0.3);
    let mut unknown = Some(program.clone());
    assert!(AuthorProgramDirectory::from_programs(std::iter::from_fn(|| unknown.take())).is_err());
    struct Underreported {
        remaining: usize,
        program: Arc<xor_asset::CompiledMaterialProgram>,
    }
    impl Iterator for Underreported {
        type Item = Arc<xor_asset::CompiledMaterialProgram>;
        fn next(&mut self) -> Option<Self::Item> {
            if self.remaining == 0 {
                return None;
            }
            self.remaining -= 1;
            Some(self.program.clone())
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (0, Some(1))
        }
    }
    assert!(AuthorProgramDirectory::from_programs(Underreported {
        remaining: 2,
        program
    })
    .is_err());
}
