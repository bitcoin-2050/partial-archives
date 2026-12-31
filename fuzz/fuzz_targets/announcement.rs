// Copyright 2026 Mounir R'Quiba
// SPDX-License-Identifier: Apache-2.0

//! An announcement read from any bytes: it never panics, never keeps a class at or past the class
//! count, and what it reads encodes back to the very bytes read.

#![no_main]

use bitcoin2050_partial_archives::{ArchiveAnnouncement, MAX_FEATURE_DATA_BYTES};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(announcement) = ArchiveAnnouncement::decode(data) else {
        return;
    };
    assert!(data.len() <= MAX_FEATURE_DATA_BYTES);
    for class in &announcement.served_classes {
        assert!(*class < announcement.class_count);
    }
    assert_eq!(announcement.encode().as_deref(), Ok(data));
});
