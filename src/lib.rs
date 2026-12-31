// Copyright 2026 Mounir R'Quiba
// SPDX-License-Identifier: Apache-2.0

//! The rule by which Bitcoin nodes can share the history of the chain: each keeps a part of the
//! old blocks, and sees which parts too few others keep. Nothing promises that every block is kept:
//! that depends on how many nodes follow the rule, and on what each one chooses.
//!
//! Use it when you write a node, or any program that keeps old blocks and cannot keep them all.
//!
//! - Which blocks a node keeps: [`ArchiveClasses`], over units of two weeks ([`UnitSize`]).
//! - What it tells its peers: [`ArchiveAnnouncement`], the data of a `feature` message (BIP434).
//! - Which part it takes besides its own when one is about to be lost: [`decide_extra_class`].
//!
//! This crate opens no connection and no file: it takes numbers and bytes, and gives decisions.

#![warn(missing_debug_implementations)]

mod announcement;
mod choice;
mod classes;
mod feature_message;

pub use announcement::{
    AnnouncementError, ArchiveAnnouncement, FEATURE_DATA_VERSION, FEATURE_IDENTIFIER,
    FEATURE_REFERENCE, MAX_CLASS_COUNT, MAX_FEATURE_DATA_BYTES,
};
pub use choice::{
    AT_RISK_HOLDERS, ChoiceRules, ClassHolders, ExtraClass, ExtraDecision, MINIMUM_HOLD_DAYS,
    SWITCH_GAP_HOLDERS, Situation, decide_extra_class,
};
pub use classes::{ArchiveClasses, ArchiveUnit, ClassesError, STANDARD_UNIT_BLOCKS, UnitSize};

/// Compiles the examples of the README with the doctests, so that they never go stale.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;
