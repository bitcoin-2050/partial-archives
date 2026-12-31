// Copyright 2026 Mounir R'Quiba
// SPDX-License-Identifier: Apache-2.0

//! The payload of the `feature` message that carries an announcement (BIP434): the identifier of the
//! feature, then its data, each with its length before it.

use std::ops::RangeInclusive;

use crate::announcement::{
    AnnouncementError, ArchiveAnnouncement, FEATURE_IDENTIFIER, MAX_FEATURE_DATA_BYTES,
};

/// The first byte of a length that takes the two bytes after it. A smaller one is the length itself.
const TWO_BYTE_LENGTH: u8 = 0xfd;
/// How many bytes the identifier of a feature takes (BIP434).
pub(crate) const IDENTIFIER_LENGTHS_BYTES: RangeInclusive<usize> = 4..=80;

impl ArchiveAnnouncement {
    /// The whole payload of the `feature` message to send, after `version` and before `verack`: the
    /// identifier of the feature, then [`ArchiveAnnouncement::encode`].
    ///
    /// # Errors
    ///
    /// Those of [`ArchiveAnnouncement::encode`].
    pub fn to_feature_payload(&self) -> Result<Vec<u8>, AnnouncementError> {
        let mut payload = Vec::new();
        write_with_length(&mut payload, &FEATURE_IDENTIFIER);
        write_with_length(&mut payload, &self.encode()?);
        Ok(payload)
    }

    /// The announcement that the payload of a `feature` message carries; `None` when it speaks of another
    /// feature, which is to be ignored. BIP434 has it ignored only when the message is well made: any other is an error.
    ///
    /// # Errors
    ///
    /// [`AnnouncementError`]: the payload is not a feature message, or it is ours and its data are not an
    /// announcement.
    pub fn from_feature_payload(
        payload: &[u8],
    ) -> Result<Option<ArchiveAnnouncement>, AnnouncementError> {
        let truncated = AnnouncementError::Truncated {
            length_bytes: payload.len(),
        };
        let (identifier, rest) = read_with_length(payload, &truncated)?;
        if !IDENTIFIER_LENGTHS_BYTES.contains(&identifier.len()) {
            return Err(AnnouncementError::IdentifierLength {
                length_bytes: identifier.len(),
            });
        }
        let (data, after) = read_with_length(rest, &truncated)?;
        if !after.is_empty() {
            return Err(AnnouncementError::BytesAfter {
                extra_bytes: after.len(),
            });
        }
        if identifier != FEATURE_IDENTIFIER {
            return Ok(None);
        }
        ArchiveAnnouncement::decode(data).map(Some)
    }
}

/// `field`, of [`MAX_FEATURE_DATA_BYTES`] bytes at most, after its length.
fn write_with_length(payload: &mut Vec<u8>, field: &[u8]) {
    match u8::try_from(field.len()) {
        Ok(length) if length < TWO_BYTE_LENGTH => payload.push(length),
        Ok(_) | Err(_) => {
            let length = u16::try_from(field.len()).unwrap_or(u16::MAX);
            payload.push(TWO_BYTE_LENGTH);
            payload.extend_from_slice(&length.to_le_bytes());
        }
    }
    payload.extend_from_slice(field);
}

/// The field that starts `bytes`, and what follows it. A length written in more bytes than it needs is
/// refused, as everywhere on the network, and a field cut short gives `truncated`.
fn read_with_length<'bytes>(
    bytes: &'bytes [u8],
    truncated: &AnnouncementError,
) -> Result<(&'bytes [u8], &'bytes [u8]), AnnouncementError> {
    let cut_short = || truncated.clone();
    let (first, rest) = bytes.split_first().ok_or_else(cut_short)?;
    if *first < TWO_BYTE_LENGTH {
        return rest
            .split_at_checked(usize::from(*first))
            .ok_or_else(cut_short);
    }
    if *first > TWO_BYTE_LENGTH {
        // Four or eight bytes of length: more than any feature may have, or a small length written long.
        return Err(AnnouncementError::LengthNotAllowed);
    }
    let (length, rest) = rest.split_first_chunk::<2>().ok_or_else(cut_short)?;
    let length = u16::from_le_bytes(*length);
    let is_allowed =
        length >= u16::from(TWO_BYTE_LENGTH) && usize::from(length) <= MAX_FEATURE_DATA_BYTES;
    if !is_allowed {
        return Err(AnnouncementError::LengthNotAllowed);
    }
    rest.split_at_checked(usize::from(length))
        .ok_or_else(cut_short)
}
