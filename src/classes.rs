// Copyright 2026 Mounir R'Quiba
// SPDX-License-Identifier: Apache-2.0

//! Which blocks an archive keeps.
//!
//! The chain is cut into units of consecutive blocks, 2,016 by default. With `S` classes, the
//! unit `u` belongs to the class `u mod S`. A node keeps one class or a few: each is a set of
//! two-week ranges spread over the whole chain. Their borders follow from the height alone, all
//! the classes grow together as the chain grows, and they weigh about the same.

use std::collections::BTreeSet;
use std::fmt;
use std::num::{NonZeroU16, NonZeroU32};

use crate::announcement::MAX_CLASS_COUNT;

/// The blocks of a standard unit: a period of difficulty adjustment, two weeks of ten-minute
/// blocks.
pub const STANDARD_UNIT_BLOCKS: NonZeroU32 = match NonZeroU32::new(2016) {
    Some(blocks) => blocks,
    None => NonZeroU32::MIN,
};

/// The separator between the class count and the kept classes, as in `40:3,17`.
const CLASS_COUNT_SEPARATOR: char = ':';
/// The separator between two kept classes.
const CLASS_SEPARATOR: char = ',';

/// The number of an archive unit: the unit `u` of a [`UnitSize`] of `n` blocks holds the
/// heights `u × n` to `u × n + n − 1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArchiveUnit(u32);

impl ArchiveUnit {
    /// The unit numbered `number`.
    #[must_use]
    pub const fn new(number: u32) -> ArchiveUnit {
        ArchiveUnit(number)
    }

    /// The unit's number.
    #[must_use]
    pub const fn number(self) -> u32 {
        self.0
    }
}

impl fmt::Display for ArchiveUnit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// How many consecutive blocks a unit holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnitSize(NonZeroU32);

impl UnitSize {
    /// The standard unit, [`STANDARD_UNIT_BLOCKS`].
    pub const STANDARD: UnitSize = UnitSize(STANDARD_UNIT_BLOCKS);

    /// A unit of `blocks` blocks: the standard one on the main chain, smaller ones on the short
    /// chains of a test.
    #[must_use]
    pub const fn of_blocks(blocks: NonZeroU32) -> UnitSize {
        UnitSize(blocks)
    }

    /// The blocks of a unit.
    #[must_use]
    pub const fn blocks(self) -> NonZeroU32 {
        self.0
    }

    /// The unit that holds `height`.
    #[must_use]
    pub const fn unit_of(self, height: u32) -> ArchiveUnit {
        ArchiveUnit(height / self.0.get())
    }

    /// The first height of `unit`, if it is a height at all.
    #[must_use]
    pub const fn first_height(self, unit: ArchiveUnit) -> Option<u32> {
        unit.0.checked_mul(self.0.get())
    }

    /// The last height of `unit`; the highest height there is for a unit that runs past
    /// it.
    #[must_use]
    pub fn last_height(self, unit: ArchiveUnit) -> u32 {
        let Some(first_height) = self.first_height(unit) else {
            return u32::MAX;
        };
        first_height.saturating_add(self.0.get() - 1)
    }
}

/// The class `unit` belongs to when the chain is cut into `class_count`: the units take the classes
/// in turn. The rule is written here only.
pub(crate) fn class_of_unit(unit: ArchiveUnit, class_count: NonZeroU16) -> u16 {
    let class = unit.number() % u32::from(class_count.get());
    // Below a class count that fits 16 bits, the remainder does too.
    u16::try_from(class).unwrap_or(u16::MAX)
}

/// Why a description of the kept classes is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClassesError {
    /// The text is not `<class count>:<class>[,<class>...]`.
    Malformed {
        /// The text given.
        text: String,
        /// What is wrong with it.
        reason: &'static str,
    },
    /// More classes than an announcement can hold ([`MAX_CLASS_COUNT`]): the node could not tell its
    /// peers what it keeps.
    TooManyClasses {
        /// The class count given.
        class_count: u16,
    },
    /// No class is kept: a partial archive keeps at least one.
    NoClassKept,
    /// A class beyond the class count: classes are numbered from 0.
    ClassOutOfRange {
        /// The class given.
        class: u16,
        /// The class count.
        class_count: u16,
    },
    /// The same class given twice.
    DuplicateClass {
        /// The class.
        class: u16,
    },
}

impl fmt::Display for ClassesError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ClassesError::Malformed { text, reason } => write!(
                formatter,
                "archive classes '{text}': {reason}; expected <class count>:<class>[,<class>...], such as 40:3,17"
            ),
            ClassesError::TooManyClasses { class_count } => write!(
                formatter,
                "archive classes: {class_count} classes, {MAX_CLASS_COUNT} at most"
            ),
            ClassesError::NoClassKept => {
                formatter.write_str("archive classes: at least one class is kept")
            }
            ClassesError::ClassOutOfRange { class, class_count } => write!(
                formatter,
                "archive class {class} is not below the class count {class_count}"
            ),
            ClassesError::DuplicateClass { class } => {
                write!(formatter, "archive class {class} is given twice")
            }
        }
    }
}

impl std::error::Error for ClassesError {}

/// The classes a partial archive keeps: of `class_count` classes, those in `kept`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveClasses {
    class_count: NonZeroU16,
    kept: BTreeSet<u16>,
}

impl ArchiveClasses {
    /// The classes `kept` of `class_count`.
    ///
    /// # Errors
    ///
    /// [`ClassesError::TooManyClasses`], [`ClassesError::NoClassKept`] or
    /// [`ClassesError::ClassOutOfRange`].
    pub fn new(
        class_count: NonZeroU16,
        kept: BTreeSet<u16>,
    ) -> Result<ArchiveClasses, ClassesError> {
        if class_count.get() > MAX_CLASS_COUNT {
            return Err(ClassesError::TooManyClasses {
                class_count: class_count.get(),
            });
        }
        if kept.is_empty() {
            return Err(ClassesError::NoClassKept);
        }
        for class in &kept {
            if *class >= class_count.get() {
                return Err(ClassesError::ClassOutOfRange {
                    class: *class,
                    class_count: class_count.get(),
                });
            }
        }
        Ok(ArchiveClasses { class_count, kept })
    }

    /// The classes described by `text`, `<class count>:<class>[,<class>...]`, such as
    /// `40:3,17`: each number written with digits alone, the classes in any order. The line break a
    /// file ends with is let through.
    ///
    /// # Errors
    ///
    /// [`ClassesError`]: a malformed text, too many classes, none kept, one out of range or twice.
    pub fn parse(text: &str) -> Result<ArchiveClasses, ClassesError> {
        let malformed = |reason| ClassesError::Malformed {
            text: text.to_owned(),
            reason,
        };
        let line = text.trim_end_matches(['\r', '\n']);
        let Some((count_text, classes_text)) = line.split_once(CLASS_COUNT_SEPARATOR) else {
            return Err(malformed("no ':' after the class count"));
        };
        let class_count = number_of(count_text)
            .and_then(NonZeroU16::new)
            .ok_or_else(|| malformed("the class count is not a number from 1 to 4040"))?;
        let mut kept = BTreeSet::new();
        for class_text in classes_text.split(CLASS_SEPARATOR) {
            let class = number_of(class_text)
                .ok_or_else(|| malformed("a class is not a number from 0 to 4039"))?;
            if !kept.insert(class) {
                return Err(ClassesError::DuplicateClass { class });
            }
        }
        ArchiveClasses::new(class_count, kept)
    }

    /// The number of classes the chain is cut into.
    #[must_use]
    pub fn class_count(&self) -> NonZeroU16 {
        self.class_count
    }

    /// The classes kept, in order.
    #[must_use]
    pub fn kept(&self) -> &BTreeSet<u16> {
        &self.kept
    }

    /// The class `unit` belongs to.
    #[must_use]
    pub fn class_of(&self, unit: ArchiveUnit) -> u16 {
        class_of_unit(unit, self.class_count)
    }

    /// Whether the block at `height` belongs to a kept class, in units of `unit_size`.
    #[must_use]
    pub fn keeps_height(&self, height: u32, unit_size: UnitSize) -> bool {
        self.keeps_unit(unit_size.unit_of(height))
    }

    /// Whether `unit` belongs to a kept class.
    #[must_use]
    pub fn keeps_unit(&self, unit: ArchiveUnit) -> bool {
        self.kept.contains(&self.class_of(unit))
    }
}

/// The number that `digits` write, if they are digits and nothing else: `+3` is no class.
fn number_of(digits: &str) -> Option<u16> {
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

impl fmt::Display for ArchiveClasses {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.class_count)?;
        let mut separator = CLASS_COUNT_SEPARATOR;
        for class in &self.kept {
            write!(formatter, "{separator}{class}")?;
            separator = CLASS_SEPARATOR;
        }
        Ok(())
    }
}
