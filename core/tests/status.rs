// Sonic
//
// Fast, lightweight and schema-less search backend
// Copyright: 2026, Rémi Bardon <remi@remibardon.name>
// License: Mozilla Public License v2.0 (MPL v2.0)

//! Feature: Index status

mod common;

use crate::common::*;

fn setup(executor: &ExecutorGuard) {
    exec!(executor -> PUSH "messages" "user:1" "chat:1" "Hello world");
    exec!(executor -> PUSH "messages" "user:1" "chat:2" "Rust is fun");
    exec!(executor -> PUSH "messages" "user:2" "chat:1" "Hey there");
    exec!(executor -> TRIGGER consolidate);
}

#[test]
fn test_bucket_status_empty() {
    init_logging();
    let executor = make_test_executor();

    let status = exec!(executor -> STATUS "messages" "user:1");
    assert_eq!(status.doc_count, 0);
    assert_eq!(status.last_ingest_timestamp, None);
}

#[test]
fn test_bucket_status_with_data() {
    init_logging();
    let executor = make_test_executor();

    setup(&executor);

    let status = exec!(executor -> STATUS "messages" "user:1");
    assert_eq!(status.doc_count, 2);
    assert!(status.last_ingest_timestamp.is_some());
    assert!(status.last_ingest_timestamp.unwrap() > 0);
    assert!(status.store_size_bytes > 0);
}

#[test]
fn test_collection_status_empty() {
    init_logging();
    let executor = make_test_executor();

    let status = exec!(executor -> STATUS "messages");
    assert_eq!(status.doc_count, 0);
    assert_eq!(status.last_ingest_timestamp, None);
}

#[test]
fn test_collection_status_with_data() {
    init_logging();
    let executor = make_test_executor();

    setup(&executor);

    let status = exec!(executor -> STATUS "messages");
    assert_eq!(status.doc_count, 3);
    assert!(status.last_ingest_timestamp.is_some());
    assert!(status.last_ingest_timestamp.unwrap() > 0);
    assert!(status.store_size_bytes > 0);
}

#[test]
fn test_status_updates_after_push() {
    init_logging();
    let executor = make_test_executor();

    let status_before = exec!(executor -> STATUS "messages" "user:1");
    assert_eq!(status_before.doc_count, 0);
    assert_eq!(status_before.last_ingest_timestamp, None);

    exec!(executor -> PUSH "messages" "user:1" "chat:1" "Hello world");

    let status_after = exec!(executor -> STATUS "messages" "user:1");
    assert_eq!(status_after.doc_count, 1);
    assert!(status_after.last_ingest_timestamp.is_some());
    assert!(status_after.last_ingest_timestamp.unwrap() > 0);
}
