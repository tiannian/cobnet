use crate::{DnsRecord, QueryRecord};
use lru::LruCache;
use std::{
    num::NonZeroUsize,
    time::{Duration, Instant},
};

struct CachedRecord {
    record: DnsRecord,
    expires_at: Instant,
}

#[derive(Default)]
pub(crate) struct Cache(Option<LruCache<QueryRecord, Vec<CachedRecord>>>);

impl Cache {
    pub fn resize(&mut self, size: usize) {
        match NonZeroUsize::new(size) {
            None => self.0 = None,
            Some(cap) => self.0.get_or_insert_with(|| LruCache::new(cap)).resize(cap),
        }
    }

    pub fn remove(&mut self, key: &QueryRecord) {
        if let Some(cache) = &mut self.0 {
            cache.pop(key);
        }
    }

    pub fn get(&mut self, key: &QueryRecord, now: Instant) -> Option<Vec<DnsRecord>> {
        let cache = self.0.as_mut()?;
        let entries = cache.get_mut(key)?;
        entries.retain(|entry| entry.expires_at > now);
        if entries.is_empty() {
            cache.pop(key);
            return None;
        }
        Some(
            entries
                .iter()
                .map(|entry| {
                    let mut record = entry.record.clone();
                    record.ttl = entry.expires_at.duration_since(now).as_secs() as u32;
                    record
                })
                .collect(),
        )
    }

    pub fn put(&mut self, key: QueryRecord, records: &[DnsRecord], now: Instant) {
        let Some(cache) = &mut self.0 else { return };
        let entries: Vec<_> = records
            .iter()
            .filter(|r| r.ttl > 0)
            .map(|record| CachedRecord {
                record: record.clone(),
                expires_at: now + Duration::from_secs(u64::from(record.ttl)),
            })
            .collect();
        if entries.is_empty() {
            cache.pop(&key);
        } else {
            cache.put(key, entries);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RecordClass, RecordType};

    #[test]
    fn lru_expiry_and_resize() {
        let mut cache = Cache::default();
        cache.resize(2);
        let now = Instant::now();
        let key = |name: &str| QueryRecord {
            name: name.into(),
            record_type: RecordType::A,
            class: RecordClass::IN,
        };
        let record = |ttl| DnsRecord {
            name: "a".into(),
            record_type: RecordType::A,
            class: RecordClass::IN,
            data: bytes::Bytes::from_static(&[192, 0, 2, 1]),
            ttl,
        };
        cache.put(key("a"), &[record(10), record(5), record(0)], now);
        cache.put(key("b"), &[record(10)], now);
        assert_eq!(
            cache.get(&key("a"), now + Duration::from_secs(2)).unwrap(),
            [record(8), record(3)]
        );
        cache.put(key("c"), &[record(10)], now);
        assert!(cache.get(&key("b"), now).is_none());
        assert_eq!(
            cache.get(&key("a"), now + Duration::from_secs(5)).unwrap(),
            [record(5)]
        );
        assert!(
            cache
                .get(&key("a"), now + Duration::from_secs(10))
                .is_none()
        );
        cache.put(key("d"), &[record(0)], now);
        assert!(cache.get(&key("d"), now).is_none());
        cache.put(key("e"), &[record(10)], now);
        cache.resize(1);
        assert!(cache.get(&key("c"), now).is_none());
        assert!(cache.get(&key("e"), now).is_some());
        cache.resize(0);
        cache.put(key("a"), &[record(10)], now);
        assert!(cache.get(&key("a"), now).is_none());
    }
}
