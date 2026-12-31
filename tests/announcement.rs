// Copyright 2026 Mounir R'Quiba
// SPDX-License-Identifier: Apache-2.0

//! The announcement of an archive: a bounded decoder, an exact round trip, each refusal with its
//! exact reason.

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use bitcoin2050_partial_archives::{
    AnnouncementError, ArchiveAnnouncement, ArchiveClasses, FEATURE_IDENTIFIER, FEATURE_REFERENCE,
    MAX_CLASS_COUNT, MAX_FEATURE_DATA_BYTES, UnitSize,
};
use bitcoin2050_primitives::Sha256;

fn announcement(class_count: u16, served: &[u16]) -> ArchiveAnnouncement {
    ArchiveAnnouncement {
        unit_blocks: 2016,
        class_count,
        served_classes: served.iter().copied().collect(),
    }
}

/// Classes 3 and 17 of 40, in standard units: 7 bytes of header and 5 of bitmap, read
/// back the same.
#[test]
fn passing_an_announcement_reads_back_as_written() {
    let written = announcement(40, &[3, 17]);

    let data = written.encode().unwrap();
    let read = ArchiveAnnouncement::decode(&data).unwrap();

    assert_eq!(data.len(), 7 + 5);
    assert_eq!(read, written);
}

/// Each malformed data is refused with its exact reason, never read as something else.
#[test]
fn breaking_malformed_data_is_refused_with_its_exact_reason() {
    let valid = announcement(40, &[3]).encode().unwrap();
    let mut later_version = valid.clone();
    later_version[0] = 2;
    let mut zero_unit = valid.clone();
    zero_unit[1..5].copy_from_slice(&0_u32.to_le_bytes());
    let mut no_class = valid.clone();
    no_class[5..7].copy_from_slice(&0_u16.to_le_bytes());
    let mut bit_past_count = announcement(37, &[3]).encode().unwrap();
    bit_past_count[11] |= 0x80;
    let mut longer_bitmap = valid.clone();
    longer_bitmap.push(0);

    assert_eq!(
        ArchiveAnnouncement::decode(&valid[..6]),
        Err(AnnouncementError::Truncated { length_bytes: 6 })
    );
    assert_eq!(
        ArchiveAnnouncement::decode(&later_version),
        Err(AnnouncementError::UnknownVersion { version: 2 })
    );
    assert_eq!(
        ArchiveAnnouncement::decode(&zero_unit),
        Err(AnnouncementError::ZeroUnit)
    );
    assert_eq!(
        ArchiveAnnouncement::decode(&no_class),
        Err(AnnouncementError::ClassCountOutOfRange { class_count: 0 })
    );
    assert_eq!(
        ArchiveAnnouncement::decode(&bit_past_count),
        Err(AnnouncementError::ClassBeyondCount { class_count: 37 })
    );
    assert_eq!(
        ArchiveAnnouncement::decode(&longer_bitmap),
        Err(AnnouncementError::BitmapLength {
            expected_bytes: 5,
            found_bytes: 6
        })
    );
    assert_eq!(
        ArchiveAnnouncement::decode(&vec![1; MAX_FEATURE_DATA_BYTES + 1]),
        Err(AnnouncementError::TooLong {
            length_bytes: MAX_FEATURE_DATA_BYTES + 1
        })
    );
    assert_eq!(
        announcement(4, &[4]).encode(),
        Err(AnnouncementError::ClassBeyondCount { class_count: 4 })
    );
}

/// The very first bit past the classes, wherever it falls in its byte.
#[test]
fn breaking_the_first_class_past_the_count_is_refused() {
    const BITMAP_POSITION: usize = 7;
    for class_count in [1_u16, 7, 9, 37, 39] {
        let mut data = announcement(class_count, &[]).encode().unwrap();
        data[BITMAP_POSITION + usize::from(class_count / 8)] |= 1 << (class_count % 8);
        assert_eq!(
            ArchiveAnnouncement::decode(&data),
            Err(AnnouncementError::ClassBeyondCount { class_count })
        );
    }
}

/// A node that serves no class yet still announces the feature, with an empty bitmap:
/// support indicated, nothing to sample.
#[test]
fn neutral_an_empty_class_set_is_announced_as_such() {
    let written = announcement(20, &[]);

    let data = written.encode().unwrap();

    assert_eq!(&data[7..], &[0, 0, 0]);
    assert_eq!(
        ArchiveAnnouncement::decode(&data).unwrap().served_classes,
        BTreeSet::new()
    );
}

/// The other way round: any data that decodes encodes back to the very bytes read.
#[test]
fn inverse_decoded_data_encodes_back_to_its_bytes() {
    for class_count in [1_u16, 7, 8, 9, 20, 40, 255, 256, MAX_CLASS_COUNT] {
        let served: Vec<u16> = (0..class_count).step_by(3).collect();
        let data = announcement(class_count, &served).encode().unwrap();

        let read = ArchiveAnnouncement::decode(&data).unwrap();

        assert_eq!(read.encode().unwrap(), data, "{class_count}");
    }
}

/// The largest class count fills BIP434's 512 bytes exactly.
#[test]
fn derived_the_largest_announcement_fills_bip434s_bound() {
    let every_class: Vec<u16> = (0..MAX_CLASS_COUNT).collect();

    let data = announcement(MAX_CLASS_COUNT, &every_class)
        .encode()
        .unwrap();

    assert_eq!(data.len(), MAX_FEATURE_DATA_BYTES);
    assert_eq!(
        announcement(MAX_CLASS_COUNT + 1, &[]).encode(),
        Err(AnnouncementError::ClassCountOutOfRange {
            class_count: MAX_CLASS_COUNT + 1
        })
    );
}

/// Peers must agree on the identifier: it is the digest of the text, whoever computes it.
#[test]
fn derived_the_identifier_is_the_digest_of_the_reference_text() {
    assert_eq!(
        Sha256::digest(FEATURE_REFERENCE.as_bytes()),
        FEATURE_IDENTIFIER
    );
}

/// Units of 2016 blocks, 40 classes: the class changes with the unit, and comes back to the first one
/// after the last.
#[test]
fn passing_the_class_of_a_height_follows_its_unit() {
    let announced = announcement(40, &[3]);

    assert_eq!(announced.class_of_height(0), 0);
    assert_eq!(announced.class_of_height(2_015), 0);
    assert_eq!(announced.class_of_height(2_016), 1);
    assert_eq!(announced.class_of_height(40 * 2_016 - 1), 39);
    assert_eq!(announced.class_of_height(40 * 2_016), 0);
}

/// The last height of all, with the smallest and the largest values that can be announced.
#[test]
fn derived_an_announcement_at_its_limits_gives_a_class_it_has() {
    for unit_blocks in [1, 2_016, u32::MAX] {
        for class_count in [1, 2, MAX_CLASS_COUNT] {
            let announced = ArchiveAnnouncement {
                unit_blocks,
                class_count,
                served_classes: BTreeSet::from([0]),
            };
            let read = ArchiveAnnouncement::decode(&announced.encode().unwrap()).unwrap();
            for height in [0, 1, 2_015, 2_016, u32::MAX - 1, u32::MAX] {
                let expected = height / unit_blocks % u32::from(class_count);
                assert_eq!(u32::from(read.class_of_height(height)), expected);
                assert!(read.class_of_height(height) < class_count);
            }
        }
    }
}

/// An announcement that no peer can send, written by hand with zeros: an answer, never a panic.
#[test]
fn breaking_an_announcement_of_zeros_is_refused_and_still_answers() {
    let of_zeros = ArchiveAnnouncement {
        unit_blocks: 0,
        class_count: 0,
        served_classes: BTreeSet::new(),
    };

    assert_eq!(of_zeros.encode(), Err(AnnouncementError::ZeroUnit));
    assert_eq!(of_zeros.class_of_height(0), 0);
    assert_eq!(of_zeros.class_of_height(u32::MAX), 0);
}

/// Our own classes and the announcement a peer reads of them give every height the same class.
#[test]
fn inverse_the_peer_finds_the_classes_we_keep() {
    let classes = ArchiveClasses::parse("40:3,17").unwrap();
    let unit_size = UnitSize::of_blocks(NonZeroU32::new(144).unwrap());
    let announced = ArchiveAnnouncement {
        unit_blocks: 144,
        class_count: 40,
        served_classes: BTreeSet::from([3, 17]),
    };

    for height in 0..3 * 40 * 144 {
        let class = announced.class_of_height(height);
        assert_eq!(class, classes.class_of(unit_size.unit_of(height)));
        assert_eq!(
            announced.served_classes.contains(&class),
            classes.keeps_height(height, unit_size)
        );
    }
}

/// The same number of classes and the same units: only then does a class mean the same blocks for both.
#[test]
fn neutral_only_a_peer_that_cuts_the_chain_alike_has_the_same_classes() {
    let mine = ArchiveClasses::parse("20:3").unwrap();
    let theirs = ArchiveClasses::parse("20:7").unwrap();
    let cut_in_forty = ArchiveClasses::parse("40:3").unwrap();
    let half_units = UnitSize::of_blocks(NonZeroU32::new(1_008).unwrap());

    let announced = |classes, units| ArchiveAnnouncement::announcing(classes, units);
    assert!(announced(&theirs, UnitSize::STANDARD).cuts_like(&mine, UnitSize::STANDARD));
    assert!(!announced(&cut_in_forty, UnitSize::STANDARD).cuts_like(&mine, UnitSize::STANDARD));
    assert!(!announced(&theirs, half_units).cuts_like(&mine, UnitSize::STANDARD));
}
