// Sonic
//
// Fast, lightweight and schema-less search backend
// Copyright: 2019, Valerian Saliou <valerian@valeriansaliou.name>
// Copyright: 2026, Rémi Bardon <remi@remibardon.name>
// License: Mozilla Public License v2.0 (MPL v2.0)

use std::fs;
use std::path::Path;

use crate::store::{StoreItem, StoreKeyerHasher};
use crate::store::fst::StoreFSTPathMode;
use crate::store::kv::{StoreKVAcquireMode, StoreKVActionBuilder};

pub struct StoreStatus {
    pub doc_count: u64,
    pub store_size_bytes: u64,
    pub last_ingest_timestamp: Option<u64>,
}

impl super::Executor {
    pub fn status(&self, item: StoreItem) -> Result<StoreStatus, ()> {
        match item {
            StoreItem(collection, Some(bucket), None) => self.status_bucket(collection, bucket),
            StoreItem(collection, None, None) => self.status_collection(collection),
            _ => Err(()),
        }
    }

    fn status_bucket(
        &self,
        collection: crate::store::StoreItemPart<'_>,
        bucket: crate::store::StoreItemPart<'_>,
    ) -> Result<StoreStatus, ()> {
        let _kv_read_guard = self.kv_pool.lock_read_access();
        let _fst_read_guard = self.fst_pool.lock_read_access();

        if let Ok(kv_store) = self
            .kv_pool
            .acquire(StoreKVAcquireMode::OpenOnly, collection.as_str())
        {
            let (doc_count, last_ingest) = if kv_store.is_some() {
                executor_kv_lock_read!(kv_store);

                let kv_action = StoreKVActionBuilder::access(bucket, kv_store.clone());

                let doc_count = kv_action.count_objects().map(|c| c as u64).unwrap_or(0);
                let last_ingest = kv_action.get_last_ingested().unwrap_or(None);

                (doc_count, last_ingest)
            } else {
                (0, None)
            };

            let fst_size = self.fst_file_size(collection.as_str(), bucket.as_str());
            let kv_size = self.kv_store_size(collection.as_str());

            Ok(StoreStatus {
                doc_count,
                store_size_bytes: kv_size + fst_size,
                last_ingest_timestamp: last_ingest,
            })
        } else {
            Err(())
        }
    }

    fn status_collection(
        &self,
        collection: crate::store::StoreItemPart<'_>,
    ) -> Result<StoreStatus, ()> {
        let _kv_read_guard = self.kv_pool.lock_read_access();
        let _fst_read_guard = self.fst_pool.lock_read_access();

        if let Ok(kv_store) = self
            .kv_pool
            .acquire(StoreKVAcquireMode::OpenOnly, collection.as_str())
        {
            let (doc_count, last_ingest) = if let Some(kv_store_ref) = kv_store.as_ref() {
                executor_kv_lock_read!(kv_store);

                let doc_count = kv_store_ref.count_all_objects().unwrap_or(0);
                let last_ingest = kv_store_ref.get_max_last_ingested().unwrap_or(None);

                (doc_count, last_ingest)
            } else {
                (0, None)
            };

            let kv_size = self.kv_store_size(collection.as_str());
            let fst_size = self.fst_collection_size(collection.as_str());

            Ok(StoreStatus {
                doc_count,
                store_size_bytes: kv_size + fst_size,
                last_ingest_timestamp: last_ingest,
            })
        } else {
            Err(())
        }
    }

    fn kv_store_size(&self, collection: &str) -> u64 {
        let collection_hash = StoreKeyerHasher::to_compact(collection);
        let collection_path = self.app_conf.store.kv.path.join(format!("{:x}", collection_hash));

        Self::dir_size(&collection_path)
    }

    fn fst_file_size(&self, collection: &str, bucket: &str) -> u64 {
        let collection_hash = StoreKeyerHasher::to_compact(collection);
        let bucket_hash = StoreKeyerHasher::to_compact(bucket);

        let fst_path = self
            .app_conf
            .store
            .fst
            .path
            .join(format!("{:x}", collection_hash))
            .join(format!(
                "{:x}{}",
                bucket_hash,
                StoreFSTPathMode::Permanent.extension()
            ));

        if fst_path.exists() {
            fs::metadata(&fst_path).map(|m| m.len()).unwrap_or(0)
        } else {
            0
        }
    }

    fn fst_collection_size(&self, collection: &str) -> u64 {
        let collection_hash = StoreKeyerHasher::to_compact(collection);
        let collection_path = self
            .app_conf
            .store
            .fst
            .path
            .join(format!("{:x}", collection_hash));

        if !collection_path.exists() {
            return 0;
        }

        let mut total_size = 0;
        let fst_extension = StoreFSTPathMode::Permanent.extension();

        if let Ok(entries) = fs::read_dir(&collection_path) {
            for entry in entries.flatten() {
                if let Some(file_name) = entry.file_name().to_str() {
                    if file_name.ends_with(fst_extension) {
                        if let Ok(metadata) = entry.metadata() {
                            total_size += metadata.len();
                        }
                    }
                }
            }
        }

        total_size
    }

    fn dir_size(path: &Path) -> u64 {
        if !path.exists() {
            return 0;
        }

        let mut total_size = 0;

        if let Ok(entries) = fs::read_dir(path) {
            for entry in entries.flatten() {
                if let Ok(metadata) = entry.metadata() {
                    if metadata.is_file() {
                        total_size += metadata.len();
                    } else if metadata.is_dir() {
                        total_size += Self::dir_size(&entry.path());
                    }
                }
            }
        }

        total_size
    }
}
