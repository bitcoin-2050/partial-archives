// Copyright 2026 Mounir R'Quiba
// SPDX-License-Identifier: Apache-2.0

//! The message that tells the other nodes what one keeps, whole: the identifier of the feature and its data.

#![allow(
    clippy::unwrap_used,
    reason = "a failure is the test failure, with its location"
)]

use bitcoin2050_partial_archives::{
    AnnouncementError, ArchiveAnnouncement, ArchiveClasses, FEATURE_IDENTIFIER, MAX_CLASS_COUNT,
    UnitSize,
};

fn announcement_of(classes: &str) -> ArchiveAnnouncement {
    let kept = ArchiveClasses::parse(classes).unwrap();
    ArchiveAnnouncement::announcing(&kept, UnitSize::STANDARD)
}

#[test]
fn passing_the_message_holds_the_identifier_then_the_data() {
    let announcement = announcement_of("20:3");
    let data = announcement.encode().unwrap();
    let mut expected = vec![32];
    expected.extend(FEATURE_IDENTIFIER);
    expected.push(u8::try_from(data.len()).unwrap());
    expected.extend(&data);
    assert_eq!(announcement.to_feature_payload(), Ok(expected));
}

#[test]
fn breaking_a_message_cut_or_followed_by_anything_is_refused() {
    let payload = announcement_of("20:3").to_feature_payload().unwrap();
    for length_bytes in 0..payload.len() {
        let cut = payload.get(..length_bytes).unwrap();
        assert_eq!(
            ArchiveAnnouncement::from_feature_payload(cut),
            Err(AnnouncementError::Truncated { length_bytes })
        );
    }
    let mut longer = payload;
    longer.push(0);
    assert_eq!(
        ArchiveAnnouncement::from_feature_payload(&longer),
        Err(AnnouncementError::BytesAfter { extra_bytes: 1 })
    );
}

/// A few bytes said in three bytes, 256 said in five, and 513 bytes: none is a length that the network takes.
#[test]
fn breaking_a_length_written_otherwise_is_refused_for_what_it_is() {
    let payload = announcement_of("20:3").to_feature_payload().unwrap();
    let (identifier, data) = payload.split_at(33);
    let written_lengths: [&[u8]; 3] = [&[0xfd, 10, 0], &[0xfe, 0, 1, 0, 0], &[0xfd, 1, 2]];
    for written_length in written_lengths {
        let written = [identifier, written_length, &data[1..]].concat();
        assert_eq!(
            ArchiveAnnouncement::from_feature_payload(&written),
            Err(AnnouncementError::LengthNotAllowed),
            "{written_length:?}"
        );
    }
}

/// BIP434: an identifier of 4 to 80 bytes, then data, empty or not, and nothing after. A peer that sends anything else speaks of no
/// feature at all.
#[test]
fn breaking_a_payload_that_is_no_feature_message_is_not_another_feature() {
    let message = |identifier: &[u8], after: &[u8]| {
        let length = u8::try_from(identifier.len()).unwrap();
        [&[length][..], identifier, after].concat()
    };
    let refused = [
        (
            message(b"BIP9", &[]),
            AnnouncementError::Truncated { length_bytes: 5 },
        ),
        (
            message(b"BIP9", &[0, 7, 7]),
            AnnouncementError::BytesAfter { extra_bytes: 2 },
        ),
        (
            message(b"", &[0]),
            AnnouncementError::IdentifierLength { length_bytes: 0 },
        ),
        (
            message(b"BIP", &[0]),
            AnnouncementError::IdentifierLength { length_bytes: 3 },
        ),
        (
            message(&[b'x'; 81], &[0]),
            AnnouncementError::IdentifierLength { length_bytes: 81 },
        ),
    ];
    for (payload, error) in refused {
        assert_eq!(
            ArchiveAnnouncement::from_feature_payload(&payload),
            Err(error)
        );
    }
    for identifier in [&b"BIP9"[..], &[b'x'; 80]] {
        assert_eq!(
            ArchiveAnnouncement::from_feature_payload(&message(identifier, &[0])),
            Ok(None)
        );
    }
}

/// Another feature whose identifier is a digest too, as BIP434 advises: ours alone is ours.
#[test]
fn neutral_another_digest_is_none_of_ours() {
    let payload = announcement_of("20:3").to_feature_payload().unwrap();
    for place in [1, 32] {
        let mut of_another = payload.clone();
        of_another[place] ^= 1;
        assert_eq!(
            ArchiveAnnouncement::from_feature_payload(&of_another),
            Ok(None)
        );
    }
}

/// Every node may announce features that this one does not know.
#[test]
fn neutral_another_feature_is_none_of_ours() {
    let mut payload = vec![4];
    payload.extend(b"BIP9");
    payload.push(0);
    assert_eq!(
        ArchiveAnnouncement::from_feature_payload(&payload),
        Ok(None)
    );
}

/// Data of 252, 253 and 512 bytes: where the length starts to take three bytes, and the longest there is.
#[test]
fn inverse_the_message_gives_the_announcement_back_at_every_length() {
    for class_count in [1, 20, (252 - 7) * 8, (253 - 7) * 8, MAX_CLASS_COUNT] {
        let last_class = class_count - 1;
        let announcement =
            announcement_of(&format!("{class_count}:0,{last_class}").replace(":0,0", ":0"));
        let payload = announcement.to_feature_payload().unwrap();
        assert_eq!(
            ArchiveAnnouncement::from_feature_payload(&payload),
            Ok(Some(announcement)),
            "{class_count} classes"
        );
    }
}

/// What is announced is what is kept, to the block.
#[test]
fn derived_the_announcement_of_what_is_kept_serves_the_same_heights() {
    let kept = ArchiveClasses::parse("20:3,17").unwrap();
    let announcement = ArchiveAnnouncement::announcing(&kept, UnitSize::STANDARD);
    for height in (0..1_000_000).step_by(997) {
        let is_served = announcement
            .served_classes
            .contains(&announcement.class_of_height(height));
        assert_eq!(is_served, kept.keeps_height(height, UnitSize::STANDARD));
    }
}
