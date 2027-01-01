//! A deployment binds each authorized data owner to its own record store.
//! Partition keys are data, never credentials or paths.
use hexu_plugin_api::host::Contract;
use std::io;

pub const RECORDS: Contract<dyn Records> = Contract::new("storage.records", 1);

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Partition {
    pub tenant: String,
    pub namespace: String,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Record {
    pub key: String,
    pub value: Vec<u8>,
}

/// Atomic single-key replacement and idempotent deletion. No implicit
/// transactions across calls, subscriptions, or cross-page snapshots.
pub trait Records: Send + Sync {
    /// Atomic create. Return false on an existing key without overwriting it.
    fn insert_once(&self, partition: &Partition, key: &str, value: &[u8]) -> io::Result<bool>;
    fn put(&self, partition: &Partition, key: &str, value: &[u8]) -> io::Result<()>;
    fn get(&self, partition: &Partition, key: &str) -> io::Result<Option<Vec<u8>>>;
    fn remove(&self, partition: &Partition, key: &str) -> io::Result<()>;
    /// Return at most limit records in ascending UTF-8 byte order, strictly
    /// after the cursor. An empty page signals the end for a positive limit.
    fn scan(
        &self,
        partition: &Partition,
        after: Option<&str>,
        limit: usize,
    ) -> io::Result<Vec<Record>>;
}
