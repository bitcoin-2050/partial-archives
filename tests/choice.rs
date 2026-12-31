// Copyright 2026 Mounir R'Quiba
// SPDX-License-Identifier: Apache-2.0

//! The class a node takes besides its own.

#![allow(
    clippy::unwrap_used,
    reason = "a failure is the test failure, with its location"
)]

use std::collections::BTreeSet;

use bitcoin2050_partial_archives::{
    ChoiceRules, ClassHolders, ExtraClass, ExtraDecision, Situation, decide_extra_class,
};

const OWN_CLASS: u16 = 1;

/// The decision of a node that keeps the class 1 for good.
fn decide(
    holders: &[u32],
    extra: Option<ExtraClass>,
    now_unix_seconds: u64,
    drawn: u64,
) -> ExtraDecision {
    let situation = Situation {
        holders: &ClassHolders::new(holders.to_vec()),
        own_classes: &BTreeSet::from([OWN_CLASS]),
        not_found: &BTreeSet::new(),
        extra,
        has_room_for_extra: true,
        now_unix_seconds,
        drawn,
    };
    decide_extra_class(&situation, &ChoiceRules::default())
}

/// A number drawn by a node whose turn it is to leave a class of `holders`, once the hold is over.
fn drawn_by_a_leaver(holders: &[u32], extra: Option<ExtraClass>) -> u64 {
    let hold_seconds = ChoiceRules::default().minimum_hold_seconds;
    (0..1_000)
        .find(|drawn| decide(holders, extra, hold_seconds, *drawn) != ExtraDecision::Keep)
        .unwrap()
}

/// The same with a full disk, one hold after the node's start.
fn decide_without_room(holders: &[u32], extra: Option<ExtraClass>, drawn: u64) -> ExtraDecision {
    let situation = Situation {
        holders: &ClassHolders::new(holders.to_vec()),
        own_classes: &BTreeSet::from([OWN_CLASS]),
        not_found: &BTreeSet::new(),
        extra,
        has_room_for_extra: false,
        now_unix_seconds: ChoiceRules::default().minimum_hold_seconds,
        drawn,
    };
    decide_extra_class(&situation, &ChoiceRules::default())
}

/// Nobody can give the class 0 any more, and the class 2 has one holder left: it is that one which can still be saved.
#[test]
fn passing_a_class_that_is_lost_gives_way_to_the_next_rarest() {
    let holders = ClassHolders::new(vec![0, 4, 1, 4]);
    let decide = |not_found: &[u16]| {
        let situation = Situation {
            holders: &holders,
            own_classes: &BTreeSet::from([OWN_CLASS]),
            not_found: &not_found.iter().copied().collect(),
            extra: None,
            has_room_for_extra: true,
            now_unix_seconds: 0,
            drawn: 0,
        };
        decide_extra_class(&situation, &ChoiceRules::default())
    };
    // As long as nobody has looked for it, it is as rare as the other, and this node looks from the class 0 on.
    assert_eq!(decide(&[]), ExtraDecision::Adopt { class: 0 });
    assert_eq!(decide(&[0]), ExtraDecision::Adopt { class: 2 });
    assert_eq!(decide(&[0, 2]), ExtraDecision::Keep);
}

/// A class about to be lost is not taken by a node whose disk is full. One it already has besides its own
/// is still left for a rarer one, which takes no more room.
#[test]
fn breaking_a_full_disk_takes_no_class_more() {
    let extra = Some(ExtraClass {
        class: 2,
        since_unix_seconds: 0,
    });

    let drawn = drawn_by_a_leaver(&[0, 5, 3, 4], extra);
    let without_extra = decide_without_room(&[0, 5, 3, 4], None, drawn);
    let with_extra = decide_without_room(&[0, 5, 3, 4], extra, drawn);

    assert_eq!(without_extra, ExtraDecision::Keep);
    assert_eq!(with_extra, ExtraDecision::Switch { left: 2, taken: 0 });
}

#[test]
fn passing_the_rarest_class_is_taken_wherever_the_look_starts() {
    for drawn in 0..4 {
        let decision = decide(&[2, 0, 1, 2], None, 0, drawn);
        assert_eq!(decision, ExtraDecision::Adopt { class: 2 });
    }
}

/// Nobody holds the class 0, one node the class 2. All see it on the same day: some save the one, the others the other, and the class
/// of a single holder does not wait for months while everybody is busy with the first.
#[test]
fn breaking_a_class_with_one_holder_does_not_wait_behind_one_with_none() {
    let taken_by = |drawn| match decide(&[0, 5, 1, 5], None, 0, drawn) {
        ExtraDecision::Adopt { class } => class,
        ExtraDecision::Keep | ExtraDecision::Switch { .. } => panic!("no class was taken"),
    };
    let taken: Vec<u16> = (0..4).map(taken_by).collect();
    assert_eq!(taken, [0, 2, 2, 0]);
}

/// Nothing counted, or nothing but its own class: there is nothing to take.
#[test]
fn breaking_without_another_class_nothing_is_taken() {
    assert_eq!(decide(&[], None, 0, 0), ExtraDecision::Keep);
    assert_eq!(decide(&[9, 0], None, 0, u64::MAX), ExtraDecision::Keep);
}

/// Every class with three holders or more: nothing to adopt, nothing changes.
#[test]
fn neutral_no_class_at_risk_changes_nothing() {
    assert_eq!(decide(&[3, 5, 4, 3], None, 0, 0), ExtraDecision::Keep);
}

/// Adopted, then kept within the hold and the gap, then switched past both.
#[test]
fn inverse_the_extra_class_is_switched_only_past_the_hold_and_the_gap() {
    let hold_seconds = ChoiceRules::default().minimum_hold_seconds;
    let extra = Some(ExtraClass {
        class: 2,
        since_unix_seconds: 0,
    });

    let drawn = drawn_by_a_leaver(&[0, 5, 3, 4], extra);
    let adopted = decide(&[5, 5, 0, 4], None, 0, drawn);
    let within_hold = decide(&[0, 5, 3, 4], extra, hold_seconds - 1, drawn);
    let within_gap = decide(&[1, 5, 3, 4], extra, hold_seconds, drawn);
    let switched = decide(&[0, 5, 3, 4], extra, hold_seconds, drawn);

    assert_eq!(adopted, ExtraDecision::Adopt { class: 2 });
    assert_eq!(within_hold, ExtraDecision::Keep);
    assert_eq!(within_gap, ExtraDecision::Keep);
    assert_eq!(switched, ExtraDecision::Switch { left: 2, taken: 0 });
}

/// On a young network every class is as rare as the others: nodes that start looking at
/// different classes take different ones, and cover them all.
#[test]
fn derived_nodes_that_start_apart_share_equally_rare_classes() {
    let mut taken = BTreeSet::new();
    for drawn in 0..20 {
        let decision = decide(&[0; 20], None, 0, drawn);
        if let ExtraDecision::Adopt { class } = decision {
            taken.insert(class);
        }
    }
    let every_other_class: BTreeSet<u16> = (0..20).filter(|class| *class != OWN_CLASS).collect();
    assert_eq!(taken, every_other_class);
}

/// The operator added to the node's own classes the one it kept besides them: the place is free again,
/// and a class about to be lost takes it at once, whatever the hold and the gap.
#[test]
fn breaking_an_extra_class_that_became_its_own_does_not_hold_the_place() {
    let hold_seconds = ChoiceRules::default().minimum_hold_seconds;
    let extra = Some(ExtraClass {
        class: OWN_CLASS,
        since_unix_seconds: 0,
    });

    for now_unix_seconds in [0, hold_seconds - 1, hold_seconds] {
        let decision = decide(&[0, 5, 1, 2], extra, now_unix_seconds, 0);
        assert_eq!(decision, ExtraDecision::Adopt { class: 0 });
    }
    assert_eq!(decide(&[3, 0, 3, 3], extra, 0, 0), ExtraDecision::Keep);
}

/// Ten thousand nodes hold the class 2 and see the same thing: one in twenty leaves, and the same ones however
/// often each asks before the hold has gone by once more.
#[test]
fn breaking_those_who_hold_a_class_do_not_leave_it_together() {
    let hold_seconds = ChoiceRules::default().minimum_hold_seconds;
    let extra = Some(ExtraClass {
        class: 2,
        since_unix_seconds: 0,
    });
    let leavers_at = |now_unix_seconds: u64| -> Vec<u64> {
        (0..10_000)
            .filter(|drawn| {
                decide(&[0, 5, 10, 4], extra, now_unix_seconds, *drawn) != ExtraDecision::Keep
            })
            .collect()
    };

    let first_day = leavers_at(hold_seconds);
    let last_day = leavers_at(2 * hold_seconds - 1);
    let next_month = leavers_at(2 * hold_seconds);

    assert!((400..600).contains(&first_day.len()), "{}", first_day.len());
    assert_eq!(first_day, last_day);
    assert_ne!(first_day, next_month);
}

/// Ten nodes hold the class, give or take four, and the count is never the same twice. Who asks each day of a month, or each week,
/// leaves no more often than who asks once: the chance is that of the smallest count, one in twelve.
#[test]
fn breaking_a_count_that_moves_does_not_make_more_of_them_leave() {
    const NODES: usize = 10_000;
    const SECONDS_PER_DAY: u64 = 86_400;
    let hold_seconds = ChoiceRules::default().minimum_hold_seconds;
    let extra = Some(ExtraClass {
        class: 2,
        since_unix_seconds: 0,
    });
    let holders_on = |day: u64| 6 + u32::try_from(day * 7 % 9).unwrap();
    let leavers_asking_every = |days: usize| {
        let leaves = |drawn: &u64| {
            (0..30).step_by(days).any(|day| {
                let now = hold_seconds + day * SECONDS_PER_DAY;
                decide(&[0, 5, holders_on(day), 4], extra, now, *drawn) != ExtraDecision::Keep
            })
        };
        (0..NODES as u64).filter(leaves).count()
    };
    let asking_each_day = leavers_asking_every(1);
    assert_eq!(asking_each_day, leavers_asking_every(7));
    assert!(
        (NODES / 14..NODES / 10).contains(&asking_each_day),
        "{asking_each_day}"
    );
}

/// Each time that the hold goes by, each node draws again: of ten holders, one in twenty leaves, and in twelve times 46 in a hundred,
/// one less 0.95 to the power of 12.
#[test]
fn derived_each_hold_has_a_draw_of_its_own() {
    let hold_seconds = ChoiceRules::default().minimum_hold_seconds;
    let extra = Some(ExtraClass {
        class: 2,
        since_unix_seconds: 0,
    });
    let leaves_in_a_year = |drawn: &u64| {
        (1..=12).any(|holds| {
            decide(&[0, 5, 10, 4], extra, holds * hold_seconds, *drawn) != ExtraDecision::Keep
        })
    };
    let leavers = (0..10_000).filter(leaves_in_a_year).count();
    assert!((4_300..4_900).contains(&leavers), "{leavers}");
}

/// Two hundred nodes that gave their place in a list, and not a number drawn at random: a few leave all the same,
/// about twelve in two years.
#[test]
fn breaking_numbers_that_follow_one_another_do_not_keep_everybody_in_place() {
    const NODES: u32 = 200;
    let hold_seconds = ChoiceRules::default().minimum_hold_seconds;
    let extra = Some(ExtraClass {
        class: 2,
        since_unix_seconds: 0,
    });
    let leavers_of = |month: u64| {
        (0..u64::from(NODES))
            .filter(|place| {
                decide(&[0, 5, NODES, 4], extra, month * hold_seconds, *place)
                    != ExtraDecision::Keep
            })
            .count()
    };

    let leavers: Vec<usize> = (690..714).map(leavers_of).collect();

    assert!(
        (6..=24).contains(&leavers.iter().sum::<usize>()),
        "{leavers:?}"
    );
    assert!(leavers.iter().all(|leavers| *leavers < 5), "{leavers:?}");
}

/// A gap of zero in the rules is no reason to leave a class for one that is as well kept, or better.
#[test]
fn breaking_a_class_is_never_left_for_one_as_well_kept() {
    let rules = ChoiceRules {
        switch_gap_holders: 0,
        minimum_hold_seconds: 0,
        ..ChoiceRules::default()
    };
    for (own_holders, is_ever_left) in [(0, false), (1, false), (2, true)] {
        let is_left = (0..1_000).any(|drawn| {
            let situation = Situation {
                holders: &ClassHolders::new(vec![1, 5, own_holders]),
                own_classes: &BTreeSet::from([OWN_CLASS]),
                not_found: &BTreeSet::new(),
                extra: Some(ExtraClass {
                    class: 2,
                    since_unix_seconds: 0,
                }),
                has_room_for_extra: true,
                now_unix_seconds: 0,
                drawn,
            };
            decide_extra_class(&situation, &rules) != ExtraDecision::Keep
        });
        assert_eq!(is_left, is_ever_left, "{own_holders} holders");
    }
}

/// Numbers drawn one after the other from `state`: the generator `SplitMix64`.
struct Draws {
    state: u64,
}

impl Draws {
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut drawn = self.state;
        drawn = (drawn ^ (drawn >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        drawn = (drawn ^ (drawn >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        drawn ^ (drawn >> 31)
    }

    fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(bound).unwrap()).unwrap()
    }
}

/// A node of a crowd: its number, the class that it keeps for good, and the one that it keeps besides.
struct CrowdNode {
    drawn: u64,
    own_classes: BTreeSet<u16>,
    extra: Option<ExtraClass>,
}

const CROWD_NODES: usize = 60;
const CROWD_CLASSES: u16 = 20;

impl CrowdNode {
    fn drawn_from(draws: &mut Draws) -> CrowdNode {
        let own_class = u16::try_from(draws.below(CROWD_CLASSES.into())).unwrap();
        CrowdNode {
            drawn: draws.next(),
            own_classes: BTreeSet::from([own_class]),
            extra: None,
        }
    }

    fn classes(&self) -> BTreeSet<u16> {
        let extra_class = self.extra.map(|extra| extra.class);
        self.own_classes
            .iter()
            .copied()
            .chain(extra_class)
            .collect()
    }

    fn look_again(&mut self, holders: &ClassHolders, now_unix_seconds: u64) {
        let situation = Situation {
            holders,
            own_classes: &self.own_classes,
            not_found: &BTreeSet::new(),
            extra: self.extra,
            has_room_for_extra: true,
            now_unix_seconds,
            drawn: self.drawn,
        };
        let class = match decide_extra_class(&situation, &ChoiceRules::default()) {
            ExtraDecision::Keep => return,
            ExtraDecision::Adopt { class } => class,
            ExtraDecision::Switch { taken, .. } => taken,
        };
        self.extra = Some(ExtraClass {
            class,
            since_unix_seconds: now_unix_seconds,
        });
    }
}

/// Whether a crowd that starts from `seed` is without one of the classes, were it for a day, between its first month and the end of
/// its second year. Each node looks every day at a count two weeks old, and every twenty days one leaves for good while another comes.
fn is_a_class_ever_lost(seed: u64) -> bool {
    const DAYS: u64 = 730;
    const DAYS_TO_SETTLE: usize = 30;
    const DAYS_BETWEEN_DEPARTURES: u64 = 20;
    const COUNT_AGE_DAYS: usize = 14;
    const SECONDS_PER_DAY: u64 = 86_400;

    let mut draws = Draws { state: seed };
    let mut nodes: Vec<CrowdNode> = (0..CROWD_NODES)
        .map(|_| CrowdNode::drawn_from(&mut draws))
        .collect();
    let mut counts = Vec::new();
    for day in 0..DAYS {
        if day % DAYS_BETWEEN_DEPARTURES == 0 {
            let place = draws.below(CROWD_NODES);
            nodes[place] = CrowdNode::drawn_from(&mut draws);
        }
        let held: Vec<BTreeSet<u16>> = nodes.iter().map(CrowdNode::classes).collect();
        counts.push(ClassHolders::counted(CROWD_CLASSES, &held));
        let count_known = &counts[counts.len().saturating_sub(COUNT_AGE_DAYS + 1)];
        for node in &mut nodes {
            node.look_again(count_known, day * SECONDS_PER_DAY);
        }
    }
    let mut settled = counts.iter().skip(DAYS_TO_SETTLE);
    settled.any(|count| (0..CROWD_CLASSES).any(|class| count.holders_of(class) == 0))
}

/// Sixty nodes, twenty classes, everything drawn: the README says that fewer than one crowd in a hundred loses a class.
#[test]
fn derived_a_crowd_that_follows_the_rule_keeps_every_class() {
    const CROWDS: u64 = 100;
    let crowds_with_a_loss: Vec<u64> = (0..CROWDS)
        .filter(|seed| is_a_class_ever_lost(*seed))
        .collect();
    assert!(crowds_with_a_loss.len() < 2, "{crowds_with_a_loss:?}");
}

/// More crowds, to know how many lose a class: `cargo test --release -- --ignored`.
#[test]
#[ignore = "half a minute, optimized: the figure of the README measured on many crowds"]
fn derived_fewer_than_one_crowd_in_a_hundred_loses_a_class() {
    const CROWDS: usize = 4_000;
    let losses = (1_000_000..)
        .take(CROWDS)
        .filter(|seed| is_a_class_ever_lost(*seed))
        .count();
    println!("{losses} crowds of {CROWDS} were without a class");
    assert!(losses * 100 < CROWDS, "{losses}");
}

/// Each peer counts once for each class it sent a block of, and a class that does not exist counts for nothing.
#[test]
fn passing_holders_are_counted_from_what_each_peer_sent() {
    let peers = [
        BTreeSet::from([0, 2]),
        BTreeSet::from([2]),
        BTreeSet::from([3, 4, u16::MAX]),
    ];
    assert_eq!(
        ClassHolders::counted(4, &peers),
        ClassHolders::new(vec![1, 0, 2, 1])
    );
}
