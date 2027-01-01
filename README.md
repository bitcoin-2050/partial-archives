# bitcoin2050-partial-archives

[![tests](https://github.com/bitcoin-2050/partial-archives/actions/workflows/tests.yml/badge.svg?branch=main)](https://github.com/bitcoin-2050/partial-archives/actions/workflows/tests.yml) [![crates.io](https://img.shields.io/crates/v/bitcoin2050-partial-archives)](https://crates.io/crates/bitcoin2050-partial-archives) [![docs.rs](https://img.shields.io/docsrs/bitcoin2050-partial-archives)](https://docs.rs/bitcoin2050-partial-archives) [![license](https://img.shields.io/badge/license-Apache--2.0-blue)](https://github.com/bitcoin-2050/partial-archives/blob/main/LICENSE)

![With bitcoin2050-partial-archives, the 792 GB of old Bitcoin blocks are cut into 20 classes, and each node keeps one, of 38 to 43 GB.](https://bitcoin2050.org/pictures/partial-archives/cover.svg)

The Bitcoin chain weighs close to 800 GB, so many people delete the old blocks. This crate is a rule to share them: each node keeps a part, and can see which parts too few others keep. The more nodes follow it, the fewer old blocks are missing.

```sh
cargo add bitcoin2050-partial-archives
```

Paste this in `src/main.rs`, then `cargo run --release`:

```rust
use bitcoin2050_partial_archives::{ArchiveClasses, UnitSize};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // One class of twenty, some 40 GB. They count from 0: this one is the fourth.
    let mine = ArchiveClasses::parse("20:3")?;

    for height in [6_048, 8_064, 800_000] {
        if mine.keeps_height(height, UnitSize::STANDARD) {
            println!("keep block {height}");
        } else {
            println!("block {height} can go");
        }
    }
    Ok(())
}
```

```text
keep block 6048
block 8064 can go
block 800000 can go
```

The chain is cut into units of two weeks, dealt out to the classes like cards. **Keep your last blocks too, whatever your class**: the last 288 at least, two days, which any node may be asked for (BIP159), and which you need when the chain takes another way.

| You want to | Look at |
| --- | --- |
| know how much to keep, and draw your part | [your disk](#i-have-50-gb) |
| tell your peers what you have, and read what they have | [the announcement](#tell-your-peers-what-you-have) |
| know which part is about to be lost, and take it | [the rarest class](#save-a-part-that-is-about-to-be-lost) |
| share something else than blocks | [any number](#share-something-else) |
| know what it does not promise | [limits](#limits) |

**Want a whole program?** The [cookbook](https://bitcoin2050.org/cookbook/partial-archives/) has whole programs made with this crate, to run as they are and to take in your project: [recipes](#recipes).

Use it when you write a node, or any program that keeps old blocks and cannot keep them all. It opens no connection and no file: it takes numbers and bytes, and gives decisions. No other crate.

The words of this page:

| | |
| --- | --- |
| height | the number of a block, or of a thing of yours |
| unit | how many that follow one another stay together: `UnitSize`, 2,016 for the blocks, 1 to deal them out one by one |
| class | a share: each unit is in one, and only one. There are up to 4,040 of them |
| holder | somebody who keeps a class |

| Classes | A node keeps, at least | At most |
| ---: | ---: | ---: |
| 1 (the whole chain) | 792 GB | 792 GB |
| 10 | 78 GB | 82 GB |
| 20 | 38 GB | 43 GB |
| 40 | 18 GB | 23 GB |

Blocks as they are, one class kept, at the height 980,877. Computed from the block sizes that mempool.space publishes; `cargo test --test class_sizes` does it again. What a node keeps besides, its coins and its indexes, comes on top.

## "I have 50 GB"

![With 50 GB free, the chain is cut in 20 classes: you keep one, drawn at random, of 38 to 43 GB.](https://bitcoin2050.org/pictures/partial-archives/fifty.svg)

Take the smallest number of classes whose share fits, from the table above, and draw one of them at random, once:

```rust
use bitcoin2050_partial_archives::{ArchiveClasses, ClassesError};

/// `drawn` is a random number: from `getrandom`, or from `/dev/urandom`. Nothing when no share of the table fits.
fn class_for(gigabytes: u32, drawn: u16) -> Option<Result<ArchiveClasses, ClassesError>> {
    let class_count = match gigabytes {
        792.. => 1,
        82.. => 10,
        43.. => 20,
        23.. => 40,
        _ => return None,
    };
    let drawn_class = drawn % class_count;
    Some(ArchiveClasses::parse(&format!("{class_count}:{drawn_class}")))
}

fn main() {
    assert!(class_for(50, 47).unwrap().unwrap().kept().contains(&7));
    assert!(class_for(10, 47).is_none());
}
```

With less than 23 GB, make smaller shares: take more classes than 40.

Then write it in a file, and read it back at the next start: drawn again each time, it would never be the same.

```rust
use std::error::Error;
use std::fs;
use std::path::Path;

use bitcoin2050_partial_archives::ArchiveClasses;

fn class_of_this_node(file: &Path, drawn: &str) -> Result<ArchiveClasses, Box<dyn Error>> {
    if !file.exists() {
        // Under another name first: cut short, the write leaves no half of a class behind.
        let unfinished = file.with_extension("unfinished");
        fs::write(&unfinished, drawn)?; // "20:7", the first time
        fs::rename(&unfinished, file)?;
    }
    Ok(ArchiveClasses::parse(&fs::read_to_string(file)?)?)
}
```

Your disk grew? Halve the size of the classes and keep both halves of yours, then add others: `20:3` and `40:3,23` are the same blocks, so nothing moves. From `20:3` to `21:3`, nearly every block would change hands.

The chain grows too: a class of twenty takes some 4 GB more each year. The day it no longer fits, cut it in two in the same way, and keep one half: `40:3` in place of `20:3`.

## Tell your peers what you have

![Your classes go in an announcement, and your peers know what to ask you for.](https://bitcoin2050.org/pictures/partial-archives/announce.svg)

The peers of a node are the others that it talks to. The announcement goes in a message called `feature` (BIP434), after `version` and before `verack`. Send it only when both of you announced the version 70017 of the protocol, or a later one: below it, a node refuses the message. This makes it, and reads it on the other side:

```rust
use bitcoin2050_partial_archives::{ArchiveAnnouncement, ArchiveClasses, UnitSize};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let kept = ArchiveClasses::parse("20:3")?;
    let mine = ArchiveAnnouncement::announcing(&kept, UnitSize::STANDARD);
    let payload = mine.to_feature_payload()?; // the whole payload of the message

    // On the other side. `None` when the message speaks of something else.
    let theirs = ArchiveAnnouncement::from_feature_payload(&payload)?;
    let theirs = theirs.ok_or("another feature")?;

    // Does that peer have block 800,000?
    let class = theirs.class_of_height(800_000);
    if theirs.served_classes.contains(&class) {
        println!("ask it for the block");
    } else {
        println!("ask another");
    }
    Ok(())
}
```

A peer may cut the chain into another number of classes than you: `class_of_height` counts as that peer does. Only those that cut it as you do, says `cuts_like`, count as holders of your classes, below.

## Save a part that is about to be lost

![You ask your peers for a block of each class; when fewer than three send it, you keep that class too.](https://bitcoin2050.org/pictures/partial-archives/rarest.svg)

Ask your peers for a block of each class, and count those that really send it: saying is not having. When a class has fewer than three holders, take it too, if your disk has room for as much again:

```rust
use std::collections::BTreeSet;

use bitcoin2050_partial_archives::{
    ChoiceRules, ClassHolders, ExtraDecision, Situation, decide_extra_class,
};

fn main() {
    let situation = Situation {
        // Class 2 has one holder left. `ClassHolders::counted` counts from what each peer sent.
        holders: &ClassHolders::new(vec![6, 4, 1, 5]),
        own_classes: &BTreeSet::from([3]),
        // The classes that nobody could give you, if any: the next rarest is then saved while there is time.
        not_found: &BTreeSet::new(),
        extra: None,
        has_room_for_extra: true,
        now_unix_seconds: 1_800_000_000,
        // Drawn at random once, and written down with your class: it gives each node its turn. Lost? Draw another.
        drawn: 0x5eed,
    };
    let decision = decide_extra_class(&situation, &ChoiceRules::default());

    assert_eq!(decision, ExtraDecision::Adopt { class: 2 });
}
```

Ask again once a week, with the class you took in `extra`. It is kept for a month at least: otherwise anyone could make you download for ever, by coming and going. After that, the answer may be to leave it for a rarer one, `Switch`, but not to all who hold it at once: `drawn` gives each its turn, so that the class does not vanish the day it is well kept.

A class with no holder at all may still be found elsewhere, at an ordinary node for instance. It counts as one that has a single holder: of the nodes that see both, some save the one and some the other. When nobody can give it, put it in `not_found`. Without that, all would be sent after what is lost, and none after what is about to be.

Count over weeks, one block of a class or two per peer, and remember who sent what. The ten peers of the moment say little: with 40 classes and one kept by each node, they leave nearly every class with fewer than three holders, and four hundred leave almost none. An ordinary node, which has the whole chain, holds every class: with three of them, nothing is at risk. `ChoiceRules` holds the three and the month, if you want others.

## Share something else

Files, logs, the squares of a map or the weeks of a rota are dealt out in the same way, once each has a number. Take `UnitSize::of_blocks` with 1 to deal them out one by one, and give the number to `keeps_height`. For a name, take the first four bytes of its hash, the first one being the highest (`u32::from_be_bytes`).

## When the bytes are bad

An announcement comes from a stranger. One that is cut, too long or impossible is an error that says why:

```rust
use bitcoin2050_partial_archives::ArchiveAnnouncement;

fn main() {
    let error = ArchiveAnnouncement::decode(&[1, 0, 0]).unwrap_err();
    println!("{error}");
}
```

It prints:

```text
archive feature data of 3 bytes, shorter than its fields
```

## Recipes

Whole programs made with this crate, to run as they are and to take in your project: `cookbook play blocks-to-keep` shows the first one at work, once you have [the command](https://bitcoin2050.org/cookbook/#play-one).

| You want to | Take |
| --- | --- |
| know which blocks to keep, for the room that you have | [blocks-to-keep](https://bitcoin2050.org/cookbook/partial-archives/blocks-to-keep/) |
| keep each old log on two servers instead of four | [keep-logs](https://bitcoin2050.org/cookbook/partial-archives/keep-logs/) |
| share a long list between several machines | [my-part](https://bitcoin2050.org/cookbook/partial-archives/my-part/) |
| save the part that nobody keeps | [rescue-parts](https://bitcoin2050.org/cookbook/partial-archives/rescue-parts/) |
| add a server without moving everything | [share-records](https://bitcoin2050.org/cookbook/partial-archives/share-records/) |
| keep a file when a disk dies | [spread-file](https://bitcoin2050.org/cookbook/partial-archives/spread-file/) |
| know which peer to ask for a block | [who-has](https://bitcoin2050.org/cookbook/partial-archives/who-has/) |

[Every recipe](https://bitcoin2050.org/cookbook/all/) of the book, by trade or by a word.

## Check it yourself

It takes ten seconds. The last line looks for bytes that break it, until you stop it: it needs the nightly compiler and `cargo-fuzz`.

```sh
git clone https://github.com/bitcoin-2050/partial-archives && cd partial-archives
cargo test
(cd fuzz && cargo +nightly fuzz run --fuzz-dir . announcement)
```

- Every block belongs to one class and only one, and a peer finds in your announcement the classes you keep.
- A class weighs on the real chain what this page says, computed again from the size of its blocks.
- A hundred nodes that choose alone hold all twenty classes nine times out of ten.
- Sixty nodes keep one class each out of twenty, drawn at random, and look after the rare ones. One of them leaves for good every twenty days, and another comes. In two years, fewer than one such crowd in a hundred is ever without a class: counted on 4,000 of them with `cargo test --release -- --ignored`.
- An announcement cut, too long or impossible is refused with its exact reason.

To read the code, start with `src/classes.rs`: the others are built on it.

## Limits

It does not promise that every old block is kept somewhere. Each node chooses its part alone: with 20 classes drawn at random, 100 nodes that keep one each hold them all in about nine cases out of ten. Taking a class that lacks holders fills the gaps, while someone still has it. Where many leave every week, the last holder of a class may go before anybody has copied it.

It does not fetch, store or serve the blocks, and it does not prove that a peer keeps what it sent you: a peer can fetch a block elsewhere and pass it on.

Rust 1.89 or later, on Linux, macOS and Windows.

## License

Copyright 2026 Mounir R'Quiba. Apache License 2.0: keep the LICENSE and NOTICE files if you reuse this code.

To report a bug or send a change, read [CONTRIBUTING.md](CONTRIBUTING.md) first. Part of [Bitcoin 2050](https://bitcoin2050.org).
