use crate::{DnsRecord, DnsResult, QueryRecord};
use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition, TableHandle};
use std::{path::PathBuf, sync::Arc};
use tokio::task::spawn_blocking;

// Postcard encodes enum variants by position. Keep existing variants in order.
const LEGACY: TableDefinition<&[u8], &[u8]> = TableDefinition::new("dns_records_v1");

const RECORDS: TableDefinition<&[u8], &[u8]> = TableDefinition::new("dns_records_v2");

#[derive(serde::Deserialize)]
struct LegacyRecord {
    name: String,
    record_type: crate::RecordType,
    class: crate::RecordClass,
    ttl: u32,
    data: String,
}

impl TryFrom<LegacyRecord> for DnsRecord {
    type Error = crate::DnsError;

    fn try_from(old: LegacyRecord) -> DnsResult<Self> {
        use hickory_proto::{rr::RData, serialize::txt::RDataParser};
        let data = RData::try_from_str(u16::from(old.record_type).into(), &old.data).map_err(
            |source| crate::DnsError::LegacyRecord {
                name: old.name.clone(),
                record_type: old.record_type,
                source: Box::new(source),
            },
        )?;
        Ok(Self {
            name: old.name,
            record_type: old.record_type,
            class: old.class,
            ttl: old.ttl,
            data: Self::encode_data(&data)?,
        })
    }
}

// Creating v2 and importing v1 are atomic. Keep v1 intact for rollback.
fn initialize(tx: &redb::WriteTransaction) -> DnsResult<()> {
    if tx
        .list_tables()?
        .any(|table| table.name() == RECORDS.name())
    {
        tx.open_table(RECORDS)?;
        return Ok(());
    }
    let mut table = tx.open_table(RECORDS)?;
    if tx.list_tables()?.any(|table| table.name() == LEGACY.name()) {
        let legacy = tx.open_table(LEGACY)?;
        for row in legacy.iter()? {
            let (key, value) = row?;
            let old: Vec<LegacyRecord> = postcard::from_bytes(value.value())?;
            let records = old
                .into_iter()
                .map(DnsRecord::try_from)
                .collect::<DnsResult<Vec<_>>>()?;
            table.insert(key.value(), postcard::to_stdvec(&records)?.as_slice())?;
        }
    }
    Ok(())
}

pub(crate) struct Storage(Arc<Database>);

impl Storage {
    pub async fn open(path: PathBuf) -> DnsResult<Self> {
        spawn_blocking(move || {
            let db = Database::create(path)?;
            let tx = db.begin_write()?;
            initialize(&tx)?;
            tx.commit()?;
            Ok(Self(Arc::new(db)))
        })
        .await?
    }

    pub async fn get(&self, key: &QueryRecord) -> DnsResult<Option<Vec<DnsRecord>>> {
        let db = self.0.clone();
        let key = postcard::to_stdvec(key)?;
        spawn_blocking(move || {
            let tx = db.begin_read()?;
            let table = tx.open_table(RECORDS)?;
            Ok(table
                .get(key.as_slice())?
                .map(|v| postcard::from_bytes(v.value()))
                .transpose()?)
        })
        .await?
    }

    pub async fn set(&self, key: &QueryRecord, record: DnsRecord) -> DnsResult<()> {
        let db = self.0.clone();
        let key = postcard::to_stdvec(key)?;
        spawn_blocking(move || {
            let tx = db.begin_write()?;
            {
                let mut table = tx.open_table(RECORDS)?;
                let mut records: Vec<DnsRecord> = table
                    .get(key.as_slice())?
                    .map(|v| postcard::from_bytes(v.value()))
                    .transpose()?
                    .unwrap_or_default();
                for existing in &mut records {
                    existing.ttl = record.ttl;
                }
                if !records.iter().any(|r| r.data == record.data) {
                    records.push(record);
                }
                table.insert(key.as_slice(), postcard::to_stdvec(&records)?.as_slice())?;
            }
            tx.commit()?;
            Ok(())
        })
        .await?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RecordClass, RecordType};

    #[tokio::test]
    async fn migrates_legacy_text_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("legacy.redb");
        let key = QueryRecord {
            name: "example.org".into(),
            record_type: RecordType::A,
            class: RecordClass::IN,
        };
        {
            let db = Database::create(&path).unwrap();
            let tx = db.begin_write().unwrap();
            let value = postcard::to_stdvec(&vec![(
                &key.name,
                key.record_type,
                key.class,
                60u32,
                "192.0.2.1",
            )])
            .unwrap();
            tx.open_table(LEGACY)
                .unwrap()
                .insert(
                    postcard::to_stdvec(&key).unwrap().as_slice(),
                    value.as_slice(),
                )
                .unwrap();
            tx.commit().unwrap();
        }
        let storage = Storage::open(path.clone()).await.unwrap();
        let mut record = storage.get(&key).await.unwrap().unwrap().remove(0);
        assert_eq!(record.data.as_ref(), &[192, 0, 2, 1]);
        record.data = bytes::Bytes::from_static(&[255, 0, 0, 1]);
        storage.set(&key, record.clone()).await.unwrap();
        drop(storage);
        let reopened = Storage::open(path).await.unwrap();
        assert_eq!(reopened.get(&key).await.unwrap().unwrap()[1], record);
    }
}
