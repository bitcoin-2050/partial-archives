// Copyright 2026 Mounir R'Quiba
// SPDX-License-Identifier: Apache-2.0

//! What a class weighs on the main chain, from the bytes of each unit up to the height 980,877
//! (`tests/data/README.md`).

use bitcoin2050_partial_archives::{ArchiveClasses, ArchiveUnit};

const UNIT_BYTES_TABLE: &str = include_str!("data/mainnet-unit-bytes.tsv");
const BYTES_PER_MEGABYTE: u64 = 1_000_000;

/// The bytes of each unit, from the last column of the table.
fn unit_bytes() -> Vec<u64> {
    UNIT_BYTES_TABLE
        .lines()
        .skip(1)
        .map(|line| line.rsplit('\t').next().unwrap().parse().unwrap())
        .collect()
}

/// The megabytes of each of the classes, the lightest first.
fn class_megabytes(class_count: u16) -> Vec<u64> {
    let units = unit_bytes();
    let mut megabytes: Vec<u64> = (0..class_count)
        .map(|class| {
            let classes = ArchiveClasses::parse(&format!("{class_count}:{class}")).unwrap();
            let kept = (0_u32..).zip(&units);
            let kept = kept.filter(|(number, _)| classes.keeps_unit(ArchiveUnit::new(*number)));
            kept.map(|(_, bytes)| bytes).sum::<u64>() / BYTES_PER_MEGABYTE
        })
        .collect();
    megabytes.sort_unstable();
    megabytes
}

/// The figures of the README.
#[test]
fn passing_the_classes_weigh_what_the_readme_says() {
    for (class_count, lightest_gigabytes, heaviest_gigabytes) in
        [(10, 77.9, 82.0), (20, 38.4, 43.1), (40, 17.9, 22.6)]
    {
        let megabytes = class_megabytes(class_count);
        let gigabytes = |weight: u64| f64::from(u32::try_from(weight).unwrap()) / 1_000.0;
        assert!((gigabytes(megabytes[0]) - lightest_gigabytes).abs() <= 0.051);
        assert!((gigabytes(*megabytes.last().unwrap()) - heaviest_gigabytes).abs() <= 0.051);
    }
}

/// The table is whole: every unit in order, two weeks each.
#[test]
fn breaking_a_missing_unit_would_be_seen() {
    for (number, line) in UNIT_BYTES_TABLE.lines().skip(1).enumerate() {
        let fields: Vec<&str> = line.split('\t').collect();
        assert_eq!(fields[0].parse(), Ok(number));
        assert_eq!(fields[1].parse(), Ok(number * 2_016));
    }
    assert_eq!(unit_bytes().len(), 487);
}

/// Whatever their count, the classes hold the whole chain, once.
#[test]
fn neutral_the_classes_add_up_to_the_chain() {
    let chain_megabytes = unit_bytes().iter().sum::<u64>() / BYTES_PER_MEGABYTE;
    for class_count in [1, 10, 20, 40, 487] {
        let total: u64 = class_megabytes(class_count).iter().sum();
        // Each class was rounded down to a megabyte.
        assert!(total <= chain_megabytes);
        assert!(total + u64::from(class_count) > chain_megabytes);
    }
}

/// Fewer classes, more alike: the spread between the lightest and the heaviest shrinks.
#[test]
fn inverse_fewer_classes_are_more_alike() {
    let spread_percent = |class_count| {
        let megabytes = class_megabytes(class_count);
        megabytes.last().unwrap() * 100 / megabytes[0]
    };
    assert!(spread_percent(10) < spread_percent(20));
    assert!(spread_percent(20) < spread_percent(40));
}

#[test]
fn derived_the_chain_weighs_792_gigabytes() {
    assert_eq!(
        unit_bytes().iter().sum::<u64>() / BYTES_PER_MEGABYTE / 1_000,
        792
    );
}

/// How often `node_count` nodes that each draw one class at random hold all of `class_count`: every
/// class missed is counted out, and what was counted out twice is counted in again.
fn chance_that_every_class_is_held(node_count: u32, class_count: u32) -> f64 {
    let mut chance = 0.0;
    let mut signed_choices = 1.0;
    for missed_classes in 0..=class_count {
        let held_share = f64::from(class_count - missed_classes) / f64::from(class_count);
        chance += signed_choices * held_share.powf(f64::from(node_count));
        signed_choices *= -f64::from(class_count - missed_classes) / f64::from(missed_classes + 1);
    }
    chance
}

/// The README says that 100 nodes hold 20 classes in about nine cases out of ten: likely, not certain.
#[test]
fn derived_a_hundred_nodes_hold_the_twenty_classes_nine_times_out_of_ten() {
    let chance = chance_that_every_class_is_held(100, 20);

    assert!((0.88..0.90).contains(&chance), "{chance}");
    let readme = include_str!("../README.md");
    assert!(
        readme
            .contains("100 nodes that keep one each hold them all in about nine cases out of ten")
    );
}
