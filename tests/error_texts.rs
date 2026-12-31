// Copyright 2026 Mounir R'Quiba
// SPDX-License-Identifier: Apache-2.0

//! Every error says what went wrong and with which values, and is a standard error, so that it goes
//! through `Box<dyn Error>`.

use std::error::Error;

use bitcoin2050_partial_archives::{AnnouncementError, ArchiveUnit, ClassesError};

fn assert_texts(cases: &[(&dyn Error, &str)]) {
    for (error, expected_text) in cases {
        assert_eq!(error.to_string(), *expected_text);
    }
}

#[test]
fn derived_an_announcement_refused_says_why() {
    assert_texts(&[
        (
            &AnnouncementError::TooLong { length_bytes: 513 },
            "archive feature data of 513 bytes, above BIP434's 512",
        ),
        (
            &AnnouncementError::Truncated { length_bytes: 6 },
            "archive feature data of 6 bytes, shorter than its fields",
        ),
        (
            &AnnouncementError::BytesAfter { extra_bytes: 1 },
            "archive feature: bytes left after its end: 1",
        ),
        (
            &AnnouncementError::IdentifierLength { length_bytes: 3 },
            "feature message: an identifier of 3 bytes, not from 4 to 80",
        ),
        (
            &AnnouncementError::LengthNotAllowed,
            "archive feature: a length above 512, or written in more bytes than it needs",
        ),
        (
            &AnnouncementError::UnknownVersion { version: 2 },
            "archive feature data of version 2, unknown",
        ),
        (
            &AnnouncementError::ZeroUnit,
            "archive feature: a unit of no block",
        ),
        (
            &AnnouncementError::ClassCountOutOfRange { class_count: 0 },
            "archive feature: 0 classes, not from 1 to 4040",
        ),
        (
            &AnnouncementError::BitmapLength {
                expected_bytes: 5,
                found_bytes: 4,
            },
            "archive feature: a bitmap of 4 bytes, 5 expected",
        ),
        (
            &AnnouncementError::ClassBeyondCount { class_count: 20 },
            "archive feature: a class at or past the class count 20",
        ),
    ]);
}

#[test]
fn derived_classes_refused_say_why() {
    assert_texts(&[
        (
            &ClassesError::Malformed {
                text: "40".to_owned(),
                reason: "no class",
            },
            "archive classes '40': no class; expected <class count>:<class>[,<class>...], such as \
             40:3,17",
        ),
        (
            &ClassesError::TooManyClasses { class_count: 4_041 },
            "archive classes: 4041 classes, 4040 at most",
        ),
        (
            &ClassesError::NoClassKept,
            "archive classes: at least one class is kept",
        ),
        (
            &ClassesError::ClassOutOfRange {
                class: 40,
                class_count: 40,
            },
            "archive class 40 is not below the class count 40",
        ),
        (
            &ClassesError::DuplicateClass { class: 3 },
            "archive class 3 is given twice",
        ),
    ]);
}

#[test]
fn derived_a_unit_prints_as_its_number() {
    assert_eq!(ArchiveUnit::new(23).to_string(), "23");
}
