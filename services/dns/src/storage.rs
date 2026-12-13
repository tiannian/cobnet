use crate::{DnsRecord, DnsResult, QueryRecord};
use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition};
use std::{path::PathBuf, sync::Arc};
use tokio::task::spawn_blocking;

// Postcard encodes enum variants by position. Keep existing variants in order.
const RECORDS: TableDefinition<&[u8], &[u8]> = TableDefinition::new("dns_records_v2");

#[derive(Clone)]
pub(crate) struct Storage(Arc<Database>);

impl Storage {
    pub async fn open(path: PathBuf) -> DnsResult<Self> {
        spawn_blocking(move || {
            let db = Database::create(path)?;
            let tx = db.begin_write()?;
            tx.open_table(RECORDS)?;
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
