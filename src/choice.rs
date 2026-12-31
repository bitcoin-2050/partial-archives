// Copyright 2026 Mounir R'Quiba
// SPDX-License-Identifier: Apache-2.0

//! Which class a node keeps besides its own: the rarest one, so that no class is lost.
//!
//! A node counts, for each class, the peers that proved they hold it by serving a block of it.
//! What a peer only claims does not count: someone who claims to hold a class they do not have
//! would otherwise make the others leave it.
//!
//! The node moves to a rarer class only when it is much rarer, and never before some time:
//! otherwise anyone could make it download for ever by coming and going.
//!
//! It does not move alone: those who hold the same class see the same thing, and if all of them left on the
//! same day the class would be lost. So each leaves only when a draw says so, about one of them every two
//! months, which leaves the others the time to see that they are fewer.

use std::collections::BTreeSet;

/// A class held by fewer peers than this is at risk.
pub const AT_RISK_HOLDERS: u32 = 3;
/// How many more holders the class kept must have than the rarest one before a node moves.
pub const SWITCH_GAP_HOLDERS: u32 = 3;
/// Days a class is kept at least.
pub const MINIMUM_HOLD_DAYS: u64 = 30;
/// Of all those who hold a class and could leave it for a rarer one, one does each time that
/// [`ChoiceRules::minimum_hold_seconds`] has gone by so many times.
const HOLDS_FOR_ONE_LEAVER: u64 = 2;
const SECONDS_PER_DAY: u64 = 86_400;
/// A class held by so many may go with the next node that leaves.
const LAST_HOLDER: u32 = 1;

/// How many peers hold each class, by class number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassHolders {
    by_class: Vec<u32>,
}

impl ClassHolders {
    /// The holders counted for the classes 0, 1, 2 and so on.
    #[must_use]
    pub fn new(by_class: Vec<u32>) -> ClassHolders {
        ClassHolders { by_class }
    }

    /// Counts the holders of `class_count` classes. Each of `peers` is the classes that one peer proved to have,
    /// by sending a block of each; a class at or past `class_count` is left out.
    #[must_use]
    pub fn counted<'peers>(
        class_count: u16,
        peers: impl IntoIterator<Item = &'peers BTreeSet<u16>>,
    ) -> ClassHolders {
        let mut by_class = vec![0_u32; usize::from(class_count)];
        for class in peers.into_iter().flatten() {
            if let Some(holders) = by_class.get_mut(usize::from(*class)) {
                *holders = holders.saturating_add(1);
            }
        }
        ClassHolders { by_class }
    }

    /// The holders of `class`; none for a class that was not counted.
    #[must_use]
    pub fn holders_of(&self, class: u16) -> u32 {
        self.by_class.get(usize::from(class)).copied().unwrap_or(0)
    }

    /// The classes counted.
    #[must_use]
    pub fn class_count(&self) -> usize {
        self.by_class.len()
    }
}

/// The class a node keeps besides its own, and since when.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtraClass {
    /// The class.
    pub class: u16,
    /// When it was chosen, in seconds since the Unix epoch.
    pub since_unix_seconds: u64,
}

/// What the node does with its extra class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtraDecision {
    /// Nothing changes.
    Keep,
    /// An extra class, at risk, where there was none.
    Adopt {
        /// The class.
        class: u16,
    },
    /// The extra class changed for a rarer one at risk.
    Switch {
        /// The class left.
        left: u16,
        /// The class taken.
        taken: u16,
    },
}

/// The rules of the choice; the defaults are [`AT_RISK_HOLDERS`], [`SWITCH_GAP_HOLDERS`] and
/// [`MINIMUM_HOLD_DAYS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChoiceRules {
    /// A class held by fewer peers than this is at risk.
    pub at_risk_holders: u32,
    /// How many more holders the extra class must have than the candidate. Zero counts as one: a class is never
    /// left for one that is as well kept.
    pub switch_gap_holders: u32,
    /// Seconds the extra class is kept at least. Past them, the node may leave it once in as long.
    pub minimum_hold_seconds: u64,
}

impl Default for ChoiceRules {
    fn default() -> ChoiceRules {
        ChoiceRules {
            at_risk_holders: AT_RISK_HOLDERS,
            switch_gap_holders: SWITCH_GAP_HOLDERS,
            minimum_hold_seconds: MINIMUM_HOLD_DAYS * SECONDS_PER_DAY,
        }
    }
}

/// What a node knows when it looks at its extra class again.
#[derive(Debug, Clone, Copy)]
pub struct Situation<'node> {
    /// The holders it counted.
    pub holders: &'node ClassHolders,
    /// The classes it keeps for good.
    pub own_classes: &'node BTreeSet<u16>,
    /// The classes that it looked for and that nobody could give: they are passed over, and the next rarest is saved while
    /// there is time. Look for them again now and then, and take out those that are found. Empty when a class can always
    /// be had from somewhere, as the blocks of a network from any whole node.
    pub not_found: &'node BTreeSet<u16>,
    /// The extra class it keeps now, if any. With room for several, put those it has among `own_classes` and ask
    /// again: they are then kept for good.
    pub extra: Option<ExtraClass>,
    /// Whether its disk has room for one class more. Without it no class is added; the extra class
    /// it has may still be left for a rarer one, which takes its place.
    pub has_room_for_extra: bool,
    /// The time, in seconds since the Unix epoch.
    pub now_unix_seconds: u64,
    /// A number of this node, drawn at random once and kept with its class. It is what keeps nodes that see the same
    /// thing from doing the same: of classes equally rare, each takes another, and those who hold a class do not
    /// leave it together.
    pub drawn: u64,
}

/// The extra class: the rarest class at risk that the node does not keep already, when it has no
/// extra class yet and has room for one, or when the one it has may and should change.
///
/// An extra class that is now one of the node's own is no extra any more: its place is free.
///
/// Ask as often as you like, once a week for example: between two answers, only the count and the time change.
#[must_use]
pub fn decide_extra_class(situation: &Situation<'_>, rules: &ChoiceRules) -> ExtraDecision {
    let Some(rarest) = rarest_at_risk(situation, rules) else {
        return ExtraDecision::Keep;
    };
    let Some(extra) = extra_besides_its_own(situation) else {
        if !situation.has_room_for_extra {
            return ExtraDecision::Keep;
        }
        return ExtraDecision::Adopt { class: rarest };
    };
    let held_seconds = situation
        .now_unix_seconds
        .saturating_sub(extra.since_unix_seconds);
    if held_seconds < rules.minimum_hold_seconds {
        return ExtraDecision::Keep;
    }
    let holders = situation.holders.holders_of(extra.class);
    let gap = holders.saturating_sub(situation.holders.holders_of(rarest));
    if gap < rules.switch_gap_holders.max(1) {
        return ExtraDecision::Keep;
    }
    if !is_its_turn_to_leave(situation, rules, holders) {
        return ExtraDecision::Keep;
    }
    ExtraDecision::Switch {
        left: extra.class,
        taken: rarest,
    }
}

/// Whether this node is one of the few, among the `holders` of its extra class, that may leave it now.
///
/// It draws one number for as long as the class must be kept, and leaves when that number is under a threshold: asking more
/// often does not make more of them leave. Nor does a count that moves: those who would leave ten holders are among those who would
/// leave six, and not others.
fn is_its_turn_to_leave(situation: &Situation<'_>, rules: &ChoiceRules, holders: u32) -> bool {
    let holds_gone_by = situation.now_unix_seconds / rules.minimum_hold_seconds.max(1);
    let drawn_for_this_hold = mixed(mixed(situation.drawn) ^ holds_gone_by);
    let nodes_for_one_leaver = HOLDS_FOR_ONE_LEAVER * u64::from(holders).max(1);
    drawn_for_this_hold < u64::MAX / nodes_for_one_leaver
}

/// `number` with its bits stirred, so that neighbors give numbers without a link: the last step of the generator
/// `SplitMix64`.
fn mixed(number: u64) -> u64 {
    let mut stirred = number.wrapping_add(0x9e37_79b9_7f4a_7c15);
    stirred = (stirred ^ (stirred >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    stirred = (stirred ^ (stirred >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    stirred ^ (stirred >> 31)
}

/// The extra class, unless the node keeps that class for good.
fn extra_besides_its_own(situation: &Situation<'_>) -> Option<ExtraClass> {
    let own_classes = situation.own_classes;
    situation
        .extra
        .filter(|extra| !own_classes.contains(&extra.class))
}

/// The class with the fewest holders, below the threshold, that the node does not keep and that somebody can give.
///
/// A class without any holder counts as one that has a single one. Nodes that see the same count would otherwise all go for what
/// nobody holds, which an ordinary node still gives, and leave alone, for as long as they must keep it, what one node may take away
/// with it. Of classes equally rare, each node takes the first after the number that it drew.
fn rarest_at_risk(situation: &Situation<'_>, rules: &ChoiceRules) -> Option<u16> {
    let holders = situation.holders;
    let class_count = u16::try_from(holders.class_count()).unwrap_or(u16::MAX);
    let start = situation.drawn.checked_rem(u64::from(class_count))?;
    let start = u16::try_from(start).ok()?;
    let extra_class = situation.extra.map(|extra| extra.class);
    (start..class_count)
        .chain(0..start)
        .filter(|class| !situation.own_classes.contains(class) && extra_class != Some(*class))
        .filter(|class| !situation.not_found.contains(class))
        .filter(|class| holders.holders_of(*class) < rules.at_risk_holders)
        .min_by_key(|class| holders.holders_of(*class).max(LAST_HOLDER))
}
