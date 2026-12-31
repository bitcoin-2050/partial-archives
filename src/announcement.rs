// Copyright 2026 Mounir R'Quiba
// SPDX-License-Identifier: Apache-2.0

//! What a node tells its peers of the units it keeps, between its `version` and its `verack`, as
//! the data of a `feature` message (BIP434).
//!
//! All integers are little-endian:
//!
//! | Bytes | Field |
//! | --- | --- |
//! | 1 | version, [`FEATURE_DATA_VERSION`] |
//! | 4 | blocks in a unit |
//! | 2 | classes the chain is cut into, `S`, from 1 to [`MAX_CLASS_COUNT`] |
//! | S / 8, rounded up | the classes served, bit `c mod 8` of byte `c / 8` for class `c` |
//!
//! There is one encoding only: the bitmap has exactly that length, its bits past `S` are zero,
//! and nothing follows it. What is decoded encodes back to the very bytes read.

use std::collections::BTreeSet;
use std::fmt;
use std::num::{NonZeroU16, NonZeroU32};

use crate::classes::{ArchiveClasses, UnitSize, class_of_unit};
use crate::feature_message::IDENTIFIER_LENGTHS_BYTES;

/// The text whose SHA-256 digest identifies the feature: BIP434 asks a feature without a BIP
/// number for a unique identifier, such as the digest of a longer reference.
pub const FEATURE_REFERENCE: &str = "Bitcoin 2050 partial archive, feature data version 1";

/// The feature's identifier: the SHA-256 digest of [`FEATURE_REFERENCE`], its 32 bytes as they are, not in
/// hexadecimal. [`ArchiveAnnouncement::to_feature_payload`] puts it where it goes.
pub const FEATURE_IDENTIFIER: [u8; 32] = [
    0xf8, 0xc8, 0xf2, 0x13, 0x3b, 0x1f, 0xc9, 0xb3, 0x24, 0x1c, 0x2e, 0x63, 0x5b, 0x13, 0xe7, 0xcb,
    0x69, 0xc3, 0x19, 0xf6, 0xaf, 0x0a, 0x24, 0x58, 0x36, 0x3e, 0xe3, 0x8e, 0xc4, 0x2e, 0x59, 0x81,
];

/// The version of the data's layout this module writes and reads.
pub const FEATURE_DATA_VERSION: u8 = 1;
/// The longest feature data BIP434 allows.
pub const MAX_FEATURE_DATA_BYTES: usize = 512;
/// Bytes before the bitmap: version, unit, class count.
const HEADER_BYTES: usize = 1 + 4 + 2;
/// The most classes whose bitmap fits the data: (512 − 7) × 8.
pub const MAX_CLASS_COUNT: u16 = 4_040;
const _: () =
    assert!(MAX_CLASS_COUNT as usize == (MAX_FEATURE_DATA_BYTES - HEADER_BYTES) * BITS_PER_BYTE);
/// Bits in a byte.
const BITS_PER_BYTE: usize = 8;

/// Why feature data is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AnnouncementError {
    /// Longer than BIP434 allows.
    TooLong {
        /// Its length.
        length_bytes: usize,
    },
    /// Shorter than its fields.
    Truncated {
        /// Its length.
        length_bytes: usize,
    },
    /// Bytes after the end of the message.
    BytesAfter {
        /// How many.
        extra_bytes: usize,
    },
    /// The length written before a field is above what BIP434 allows, or takes more bytes than it needs.
    LengthNotAllowed,
    /// No feature has an identifier of this length: BIP434 gives it from 4 to 80 bytes.
    IdentifierLength {
        /// The length found.
        length_bytes: usize,
    },
    /// Another layout than ours: a later version, to be ignored rather than misread.
    UnknownVersion {
        /// The version found.
        version: u8,
    },
    /// A unit of no block.
    ZeroUnit,
    /// No class, or more than the data can describe.
    ClassCountOutOfRange {
        /// The count found.
        class_count: u16,
    },
    /// The bitmap's length is not ⌈S / 8⌉.
    BitmapLength {
        /// The length expected.
        expected_bytes: usize,
        /// The length found.
        found_bytes: usize,
    },
    /// A bit set past the class count.
    ClassBeyondCount {
        /// The class count.
        class_count: u16,
    },
}

impl fmt::Display for AnnouncementError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnnouncementError::TooLong { length_bytes } => write!(
                formatter,
                "archive feature data of {length_bytes} bytes, above BIP434's {MAX_FEATURE_DATA_BYTES}"
            ),
            AnnouncementError::Truncated { length_bytes } => write!(
                formatter,
                "archive feature data of {length_bytes} bytes, shorter than its fields"
            ),
            AnnouncementError::BytesAfter { extra_bytes } => write!(
                formatter,
                "archive feature: bytes left after its end: {extra_bytes}"
            ),
            AnnouncementError::LengthNotAllowed => write!(
                formatter,
                "archive feature: a length above {MAX_FEATURE_DATA_BYTES}, or written in more bytes than it needs"
            ),
            AnnouncementError::IdentifierLength { length_bytes } => write!(
                formatter,
                "feature message: an identifier of {length_bytes} bytes, not from {} to {}",
                IDENTIFIER_LENGTHS_BYTES.start(),
                IDENTIFIER_LENGTHS_BYTES.end()
            ),
            AnnouncementError::UnknownVersion { version } => {
                write!(
                    formatter,
                    "archive feature data of version {version}, unknown"
                )
            }
            AnnouncementError::ZeroUnit => {
                formatter.write_str("archive feature: a unit of no block")
            }
            AnnouncementError::ClassCountOutOfRange { class_count } => write!(
                formatter,
                "archive feature: {class_count} classes, not from 1 to {MAX_CLASS_COUNT}"
            ),
            AnnouncementError::BitmapLength {
                expected_bytes,
                found_bytes,
            } => write!(
                formatter,
                "archive feature: a bitmap of {found_bytes} bytes, {expected_bytes} expected"
            ),
            AnnouncementError::ClassBeyondCount { class_count } => write!(
                formatter,
                "archive feature: a class at or past the class count {class_count}"
            ),
        }
    }
}

impl std::error::Error for AnnouncementError {}

/// What a node announces of its archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveAnnouncement {
    /// Blocks in a unit.
    pub unit_blocks: u32,
    /// Classes the chain is cut into.
    pub class_count: u16,
    /// The classes whose units it serves, each below `class_count`.
    pub served_classes: BTreeSet<u16>,
}

impl ArchiveAnnouncement {
    /// The announcement of `kept`, the units being of `unit_size`: what a node says is what it keeps.
    #[must_use]
    pub fn announcing(kept: &ArchiveClasses, unit_size: UnitSize) -> ArchiveAnnouncement {
        ArchiveAnnouncement {
            unit_blocks: unit_size.blocks().get(),
            class_count: kept.class_count().get(),
            served_classes: kept.kept().clone(),
        }
    }

    /// Whether the peer cuts the chain as you do. Its classes are then the same as yours, and it counts among their
    /// holders; otherwise the same number means other blocks.
    #[must_use]
    pub fn cuts_like(&self, classes: &ArchiveClasses, unit_size: UnitSize) -> bool {
        self.class_count == classes.class_count().get()
            && self.unit_blocks == unit_size.blocks().get()
    }

    /// The class of the block at `height`, as the node that announces `self` cuts the chain. The peer
    /// serves that block if it is one of [`Self::served_classes`].
    ///
    /// An announcement that was decoded has at least one block in a unit, and one class. In one that
    /// was not, a zero counts as one.
    #[must_use]
    pub fn class_of_height(&self, height: u32) -> u16 {
        let unit_blocks = NonZeroU32::new(self.unit_blocks).unwrap_or(NonZeroU32::MIN);
        let class_count = NonZeroU16::new(self.class_count).unwrap_or(NonZeroU16::MIN);
        class_of_unit(
            UnitSize::of_blocks(unit_blocks).unit_of(height),
            class_count,
        )
    }

    /// The feature data announcing `self`.
    ///
    /// # Errors
    ///
    /// [`AnnouncementError`]: a unit of no block, a class count out of range, or a
    /// served class at or past it.
    pub fn encode(&self) -> Result<Vec<u8>, AnnouncementError> {
        check_header_values(self.unit_blocks, self.class_count)?;
        let bitmap_bytes = bitmap_length(self.class_count);
        let mut data = Vec::with_capacity(HEADER_BYTES + bitmap_bytes);
        data.push(FEATURE_DATA_VERSION);
        data.extend_from_slice(&self.unit_blocks.to_le_bytes());
        data.extend_from_slice(&self.class_count.to_le_bytes());
        let mut bitmap = vec![0_u8; bitmap_bytes];
        for class in &self.served_classes {
            if *class >= self.class_count {
                return Err(AnnouncementError::ClassBeyondCount {
                    class_count: self.class_count,
                });
            }
            let byte_index = usize::from(*class) / BITS_PER_BYTE;
            let bit = 1_u8 << (usize::from(*class) % BITS_PER_BYTE);
            if let Some(byte) = bitmap.get_mut(byte_index) {
                *byte |= bit;
            }
        }
        data.extend_from_slice(&bitmap);
        Ok(data)
    }

    /// The announcement `data` carries, read as untrusted: its length bounded before
    /// anything else, each field checked, the encoding canonical.
    ///
    /// # Errors
    ///
    /// [`AnnouncementError`]: the first fault found.
    pub fn decode(data: &[u8]) -> Result<ArchiveAnnouncement, AnnouncementError> {
        let length_bytes = data.len();
        if length_bytes > MAX_FEATURE_DATA_BYTES {
            return Err(AnnouncementError::TooLong { length_bytes });
        }
        let truncated = AnnouncementError::Truncated { length_bytes };
        let (header, bitmap) = data
            .split_at_checked(HEADER_BYTES)
            .ok_or(truncated.clone())?;
        let [version, unit_0, unit_1, unit_2, unit_3, count_0, count_1] = header else {
            return Err(truncated);
        };
        if *version != FEATURE_DATA_VERSION {
            return Err(AnnouncementError::UnknownVersion { version: *version });
        }
        let unit_blocks = u32::from_le_bytes([*unit_0, *unit_1, *unit_2, *unit_3]);
        let class_count = u16::from_le_bytes([*count_0, *count_1]);
        check_header_values(unit_blocks, class_count)?;
        let served_classes = read_bitmap(bitmap, class_count)?;
        Ok(ArchiveAnnouncement {
            unit_blocks,
            class_count,
            served_classes,
        })
    }
}

/// A unit of at least one block, a class count from 1 to [`MAX_CLASS_COUNT`].
fn check_header_values(unit_blocks: u32, class_count: u16) -> Result<(), AnnouncementError> {
    if unit_blocks == 0 {
        return Err(AnnouncementError::ZeroUnit);
    }
    if class_count == 0 || class_count > MAX_CLASS_COUNT {
        return Err(AnnouncementError::ClassCountOutOfRange { class_count });
    }
    Ok(())
}

/// ⌈S / 8⌉.
fn bitmap_length(class_count: u16) -> usize {
    usize::from(class_count).div_ceil(BITS_PER_BYTE)
}

/// The classes `bitmap` sets, which must be exactly ⌈S / 8⌉ bytes, no bit past `S`.
fn read_bitmap(bitmap: &[u8], class_count: u16) -> Result<BTreeSet<u16>, AnnouncementError> {
    let expected_bytes = bitmap_length(class_count);
    if bitmap.len() != expected_bytes {
        return Err(AnnouncementError::BitmapLength {
            expected_bytes,
            found_bytes: bitmap.len(),
        });
    }
    let mut served_classes = BTreeSet::new();
    for (byte_index, byte) in bitmap.iter().enumerate() {
        for bit_index in 0..BITS_PER_BYTE {
            if byte & (1_u8 << bit_index) == 0 {
                continue;
            }
            let class_index = byte_index * BITS_PER_BYTE + bit_index;
            let class = u16::try_from(class_index).unwrap_or(u16::MAX);
            if class >= class_count {
                return Err(AnnouncementError::ClassBeyondCount { class_count });
            }
            served_classes.insert(class);
        }
    }
    Ok(served_classes)
}
