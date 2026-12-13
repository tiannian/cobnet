use crate::{DnsRecord, QueryRecord};
use lru::LruCache;
use std::{num::NonZeroUsize, time::Instant};

struct Entry {
    records: Vec<DnsRecord>,
    inserted: Instant,
    lifetime: u32,
}

#[derive(Default)]
pub(crate) struct Cache(Option<LruCache<QueryRecord, Entry>>);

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
        let entry = cache.get(key)?;
        let age = now.duration_since(entry.inserted).as_secs();
        if age >= u64::from(entry.lifetime) {
            cache.pop(key);
            return None;
        }
        let mut records = entry.records.clone();
        for record in &mut records {
            record.ttl -= age as u32;
        }
        Some(records)
    }

    pub fn put(&mut self, key: QueryRecord, records: &[DnsRecord], inserted: Instant) {
        let Some(cache) = &mut self.0 else { return };
        if let Some(lifetime @ 1..) = records.iter().map(|r| r.ttl).min() {
            cache.put(
                key,
                Entry {
                    records: records.to_vec(),
                    inserted,
                    lifetime,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RecordClass, RecordType};
    use std::time::Duration;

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
            data: "192.0.2.1".into(),
            ttl,
        };
        cache.put(key("a"), &[record(10), record(5)], now);
        cache.put(key("b"), &[record(10)], now);
        assert_eq!(
            cache.get(&key("a"), now + Duration::from_secs(2)).unwrap(),
            [record(8), record(3)]
        );
        cache.put(key("c"), &[record(10)], now);
        assert!(cache.get(&key("b"), now).is_none());
        assert!(cache.get(&key("a"), now + Duration::from_secs(5)).is_none());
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
