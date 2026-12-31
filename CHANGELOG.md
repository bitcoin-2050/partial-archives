# Changelog

Versions follow [semantic versioning](https://semver.org).

## 1.0.0

First version. The rule by which Bitcoin nodes can share the history of the chain: each keeps a part of the old blocks.

- Cut the chain into classes, and say which ones you keep: `ArchiveClasses::new`, or `ArchiveClasses::parse` on a text such as `20:3`.
- Write your classes as the same text again: `ArchiveClasses` implements `Display`.
- Ask whether a block is yours to keep with `keeps_height`, or a whole unit with `keeps_unit`.
- Get the class of a unit with `class_of`, the classes you keep with `kept`, and how many the chain is cut into with `class_count`.
- Choose how many blocks in a row stay together: `UnitSize::STANDARD`, two weeks of them, or `UnitSize::of_blocks`.
- Go from a height to its `ArchiveUnit` with `unit_of`, and back to its heights with `first_height` and `last_height`.
- Tell your peers which classes you serve: `ArchiveAnnouncement::announcing`, then `to_feature_payload` for a `feature` message (BIP434).
- Read the announcement of a peer, as bytes from a stranger, with `from_feature_payload`: `None` when it is another feature.
- Write and read the data of the announcement alone with `encode` and `decode`, when you build the message yourself.
- Know whether a peer says that it has a block, `class_of_height` then `served_classes`, and whether it cuts the chain as you do, `cuts_like`.
- Count who holds each class from what each peer sent you: `ClassHolders::counted`, `ClassHolders::new`, `holders_of`.
- Decide which class to save besides your own with `decide_extra_class`: `Adopt` one at risk, `Switch` to a rarer one, or `Keep`.
- Describe what your node knows with `Situation` and `ExtraClass`: its room, the time, its draw, what nobody could give.
- Change the holders under which a class is at risk, the gap before a switch and the time a class is kept, with `ChoiceRules`.
- Reach the constants: `FEATURE_IDENTIFIER`, `FEATURE_REFERENCE`, `FEATURE_DATA_VERSION`, `MAX_FEATURE_DATA_BYTES`, `MAX_CLASS_COUNT`.
- Learn why a text or an announcement is refused from `ClassesError` and `AnnouncementError`.
- Deal out anything that has a number, files or logs, in the same way: `keeps_height` takes any number.
- No connection and no file is opened, no block is fetched or served, and nothing promises that every old block is kept.
- Rust 1.89 or later, on Linux, macOS and Windows, without `unsafe` code.
