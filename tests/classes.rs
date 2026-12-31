// Copyright 2026 Mounir R'Quiba
// SPDX-License-Identifier: Apache-2.0

//! Which blocks belong to which class, and the text that names the classes kept.

use std::collections::BTreeSet;
use std::num::NonZeroU16;

use bitcoin2050_partial_archives::{
    ArchiveAnnouncement, ArchiveClasses, ArchiveUnit, ClassesError, MAX_CLASS_COUNT,
    STANDARD_UNIT_BLOCKS, UnitSize,
};

/// Of 20 classes, class 3 keeps the units 3, 23, 43 and so on: heights 6,048 to 8,063, then
/// 46,368 to 48,383.
#[test]
fn passing_a_class_keeps_one_unit_in_every_class_count() {
    let kept = ArchiveClasses::parse("20:3").unwrap();
    let keeps = |height| kept.keeps_height(height, UnitSize::STANDARD);

    assert!(keeps(6_048) && keeps(8_063));
    assert!(!keeps(6_047) && !keeps(8_064));
    assert!(keeps(46_368) && keeps(48_383));
    assert!(!keeps(48_384));
}

/// The text names the classes as written, in any order.
#[test]
fn passing_classes_are_read_from_their_text() {
    let classes = ArchiveClasses::parse("40:17,3").unwrap();

    assert_eq!(classes.class_count().get(), 40);
    assert_eq!(classes.kept(), &BTreeSet::from([3, 17]));
    assert_eq!(classes.to_string(), "40:3,17");
}

/// Each refusal names what is wrong.
#[test]
fn breaking_a_malformed_or_impossible_class_list_is_refused_with_its_reason() {
    assert_eq!(
        ArchiveClasses::parse("40:40"),
        Err(ClassesError::ClassOutOfRange {
            class: 40,
            class_count: 40
        })
    );
    assert_eq!(
        ArchiveClasses::parse("40:3,3"),
        Err(ClassesError::DuplicateClass { class: 3 })
    );
    assert_eq!(
        ArchiveClasses::parse("0:1"),
        Err(ClassesError::Malformed {
            text: "0:1".to_owned(),
            reason: "the class count is not a number from 1 to 4040"
        })
    );
    assert_eq!(
        ArchiveClasses::parse("40"),
        Err(ClassesError::Malformed {
            text: "40".to_owned(),
            reason: "no ':' after the class count"
        })
    );
    assert_eq!(
        ArchiveClasses::parse("40:-1"),
        Err(ClassesError::Malformed {
            text: "40:-1".to_owned(),
            reason: "a class is not a number from 0 to 4039"
        })
    );
    assert_eq!(
        ArchiveClasses::new(NonZeroU16::new(4).unwrap(), BTreeSet::new()),
        Err(ClassesError::NoClassKept)
    );
}

/// The class is written in a file, by hand or by a shell, and read again at each start.
#[test]
fn inverse_a_line_read_from_a_file_is_the_classes_written() {
    let written = ArchiveClasses::parse("40:3").unwrap();

    assert_eq!(ArchiveClasses::parse("40:3\n").as_ref(), Ok(&written));
    assert_eq!(ArchiveClasses::parse("40:3\r\n").as_ref(), Ok(&written));
}

/// A number is digits and nothing else, and none is missing.
#[test]
fn breaking_a_list_that_only_looks_like_one_is_refused_with_its_reason() {
    let wrong_count = "the class count is not a number from 1 to 4040";
    let wrong_class = "a class is not a number from 0 to 4039";
    for (text, reason) in [
        ("+40:3", wrong_count),
        (":3", wrong_count),
        (" 40:3", wrong_count),
        ("65536:3", wrong_count),
        ("40:+3", wrong_class),
        ("40: 3", wrong_class),
        ("40:3,", wrong_class),
        ("40:,3", wrong_class),
        ("40:3:4", wrong_class),
        ("40:", wrong_class),
        ("40:65536", wrong_class),
    ] {
        let malformed = ClassesError::Malformed {
            text: text.to_owned(),
            reason,
        };
        assert_eq!(ArchiveClasses::parse(text), Err(malformed), "{text}");
    }
}

/// Zeros before a number change nothing: the list is written back without them.
#[test]
fn neutral_zeros_before_a_number_change_nothing() {
    let with_zeros = ArchiveClasses::parse("040:003").unwrap();

    assert_eq!(Ok(&with_zeros), ArchiveClasses::parse("40:3").as_ref());
    assert_eq!(with_zeros.to_string(), "40:3");
}

/// The classes cover the chain once: every unit belongs to exactly one class, so the
/// classes of one count kept by several nodes never overlap.
#[test]
fn neutral_every_unit_belongs_to_exactly_one_class() {
    let class_count = 7_u16;
    for number in 0..200 {
        let mut owners = 0;
        for class in 0..class_count {
            let classes = ArchiveClasses::new(
                NonZeroU16::new(class_count).unwrap(),
                BTreeSet::from([class]),
            )
            .unwrap();
            if classes.keeps_unit(ArchiveUnit::new(number)) {
                owners += 1;
            }
        }
        assert_eq!(owners, 1, "unit {number}");
    }
}

/// From a height to its unit and back: the unit's first and last heights hold it,
/// and the last unit stops at the highest height.
#[test]
fn inverse_a_units_heights_lead_back_to_the_unit() {
    let size = UnitSize::STANDARD;
    for height in [0, 1, 2_015, 2_016, 980_860, u32::MAX] {
        let unit = size.unit_of(height);
        let first = size.first_height(unit).unwrap();
        let last = size.last_height(unit);

        assert!(first <= height && height <= last, "height {height}");
        assert_eq!(size.unit_of(first), unit);
        assert_eq!(size.unit_of(last), unit);
    }
    assert_eq!(size.last_height(size.unit_of(u32::MAX)), u32::MAX);
}

/// What a node keeps, it can tell: the chain is never cut into more classes than an announcement
/// holds.
#[test]
fn breaking_more_classes_than_can_be_announced_are_refused() {
    for class_count in [MAX_CLASS_COUNT + 1, 5_000, u16::MAX] {
        let refusal = Err(ClassesError::TooManyClasses { class_count });
        let count = NonZeroU16::new(class_count).unwrap();
        assert_eq!(ArchiveClasses::new(count, BTreeSet::from([3])), refusal);
        assert_eq!(ArchiveClasses::parse(&format!("{class_count}:3")), refusal);
    }
}

/// Every description that is accepted is announced and read back, up to the largest one.
#[test]
fn inverse_the_classes_accepted_are_announced_and_read_back() {
    for class_count in [1, 2, 20, 4_039, MAX_CLASS_COUNT] {
        let last_class = class_count - 1;
        let classes = ArchiveClasses::parse(&format!("{class_count}:{last_class}")).unwrap();
        let announced = ArchiveAnnouncement {
            unit_blocks: STANDARD_UNIT_BLOCKS.get(),
            class_count: classes.class_count().get(),
            served_classes: classes.kept().clone(),
        };

        let read = ArchiveAnnouncement::decode(&announced.encode().unwrap());

        assert_eq!(read, Ok(announced));
    }
}
