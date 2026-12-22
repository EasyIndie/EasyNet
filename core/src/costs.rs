//! Manual VPS cost records stored in the transactional local metadata store
//! (`<state>/state.db`); legacy `<state>/costs.json` files are imported once.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::state::StateError;
use crate::store::Store;

#[derive(Debug)]
pub enum CostError {
    Invalid(String),
    State(String),
}

impl fmt::Display for CostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(message) | Self::State(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for CostError {}

impl From<StateError> for CostError {
    fn from(error: StateError) -> Self {
        Self::State(error.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CostEntry {
    pub id: u64,
    pub server: String,
    /// Decimal string with up to 4 fractional digits, e.g. "5.00".
    pub amount: String,
    pub currency: String,
    /// YYYY-MM-DD
    pub date: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CostFile {
    version: u32,
    entries: Vec<CostEntry>,
}

impl Default for CostFile {
    fn default() -> Self {
        Self {
            version: 1,
            entries: Vec::new(),
        }
    }
}

fn costs_path(root: &Path) -> std::path::PathBuf {
    root.join("costs.json")
}

fn valid_server(server: &str) -> bool {
    !server.is_empty()
        && server.len() <= 64
        && server
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

pub(crate) fn valid_date(date: &str) -> bool {
    let bytes = date.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[8..].iter().all(u8::is_ascii_digit)
        && (1..=12).contains(&date[5..7].parse::<u32>().unwrap_or(0))
        && (1..=31).contains(&date[8..10].parse::<u32>().unwrap_or(0))
}

fn valid_currency(currency: &str) -> bool {
    currency.len() == 3 && currency.bytes().all(|b| b.is_ascii_uppercase())
}

fn parse_amount(amount: &str) -> Result<u64, CostError> {
    let text = amount.trim();
    if text.is_empty() || text.starts_with('-') || text.starts_with('+') {
        return Err(CostError::Invalid(format!("invalid amount: {amount}")));
    }
    let (whole, frac) = match text.split_once('.') {
        Some((whole, frac)) => (whole, frac),
        None => (text, ""),
    };
    if whole.is_empty()
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || frac.len() > 4
        || !frac.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(CostError::Invalid(format!("invalid amount: {amount}")));
    }
    let whole: u64 = whole
        .parse()
        .map_err(|_| CostError::Invalid(format!("invalid amount: {amount}")))?;
    let frac_scaled = if frac.is_empty() {
        0
    } else {
        frac.parse::<u64>().unwrap_or(0) * 10u64.pow(4 - frac.len() as u32)
    };
    let total = whole
        .checked_mul(10_000)
        .and_then(|v| v.checked_add(frac_scaled))
        .ok_or_else(|| CostError::Invalid(format!("invalid amount: {amount}")))?;
    if total == 0 {
        return Err(CostError::Invalid(
            "amount must be greater than zero".into(),
        ));
    }
    Ok(total)
}

fn normalize_amount(amount: &str) -> Result<String, CostError> {
    let value = parse_amount(amount)?;
    let whole = value / 10_000;
    let frac = value % 10_000;
    if frac == 0 {
        Ok(format!("{whole}.00"))
    } else if frac % 100 == 0 {
        Ok(format!("{whole}.{:02}", frac / 100))
    } else {
        let mut text = format!("{whole}.{frac:04}");
        while text.ends_with('0') {
            text.pop();
        }
        Ok(text)
    }
}

fn open_store(root: &Path) -> Result<Store, CostError> {
    let store = Store::open_root(root).map_err(|e| CostError::State(e.to_string()))?;
    store
        .import_legacy::<CostFile>("costs", &costs_path(root))
        .map_err(|e| CostError::State(e.to_string()))?;
    Ok(store)
}

fn load(store: &Store) -> Result<CostFile, CostError> {
    let file: CostFile = store
        .get("costs")
        .map_err(|e| CostError::State(e.to_string()))?
        .unwrap_or_default();
    if file.version != 1 {
        return Err(CostError::State("unsupported costs.json version".into()));
    }
    Ok(file)
}

pub fn add(
    root: &Path,
    server: &str,
    amount: &str,
    currency: &str,
    date: &str,
    note: &str,
) -> Result<CostEntry, CostError> {
    if !valid_server(server) {
        return Err(CostError::Invalid(format!("invalid server name: {server}")));
    }
    let currency = currency.trim().to_ascii_uppercase();
    if !valid_currency(&currency) {
        return Err(CostError::Invalid(format!(
            "invalid currency: {currency} (use 3 letters, e.g. USD)"
        )));
    }
    let date = date.trim();
    if !valid_date(date) {
        return Err(CostError::Invalid(format!(
            "invalid date: {date} (use YYYY-MM-DD)"
        )));
    }
    let note = note.trim();
    if note.chars().count() > 200 {
        return Err(CostError::Invalid(
            "note is too long (max 200 chars)".into(),
        ));
    }
    let amount = normalize_amount(amount)?;
    let mut store = open_store(root)?;
    store
        .update::<CostFile, CostEntry>("costs", |current| {
            let mut file = current.unwrap_or_default();
            if file.version != 1 {
                return Err("unsupported costs.json version".into());
            }
            let id = file.entries.iter().map(|entry| entry.id).max().unwrap_or(0) + 1;
            let entry = CostEntry {
                id,
                server: server.to_string(),
                amount: amount.clone(),
                currency: currency.clone(),
                date: date.to_string(),
                note: note.to_string(),
            };
            file.entries.push(entry.clone());
            Ok((file, entry))
        })
        .map_err(|e| CostError::State(e.to_string()))
}

pub fn list(root: &Path, server: Option<&str>) -> Result<Vec<CostEntry>, CostError> {
    let store = open_store(root)?;
    let file = load(&store)?;
    let mut entries: Vec<CostEntry> = file
        .entries
        .into_iter()
        .filter(|entry| server.is_none_or(|want| entry.server == want))
        .collect();
    entries.sort_by(|a, b| a.date.cmp(&b.date).then(a.id.cmp(&b.id)));
    Ok(entries)
}

pub fn remove(root: &Path, id: u64) -> Result<CostEntry, CostError> {
    let mut store = open_store(root)?;
    store
        .update::<CostFile, CostEntry>("costs", |current| {
            let mut file = current.unwrap_or_default();
            if file.version != 1 {
                return Err("unsupported costs.json version".into());
            }
            let Some(position) = file.entries.iter().position(|entry| entry.id == id) else {
                return Err(format!("no cost entry with id {id}"));
            };
            let removed = file.entries.remove(position);
            Ok((file, removed))
        })
        .map_err(|e| match e {
            StateError::Store(message) if message.starts_with("no cost entry") => {
                CostError::Invalid(message)
            }
            other => CostError::State(other.to_string()),
        })
}

/// Totals in 1/10000 currency units per currency, sorted by currency.
pub fn totals(entries: &[CostEntry]) -> Result<BTreeMap<String, u64>, CostError> {
    let mut totals = BTreeMap::new();
    for entry in entries {
        let value = parse_amount(&entry.amount)?;
        *totals.entry(entry.currency.clone()).or_insert(0) += value;
    }
    Ok(totals)
}

pub fn format_amount(value: u64) -> String {
    format!("{}.{:02}", value / 10_000, (value % 10_000) / 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_list_totals_remove() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let a = add(root, "test", "5.00", "usd", "2026-12-17", "monthly").unwrap();
        let b = add(root, "test", "12.5", "USD", "2027-01-17", "").unwrap();
        let c = add(root, "other", "9.9999", "CNY", "2026-12-01", "").unwrap();
        assert_eq!(a.amount, "5.00");
        assert_eq!(b.amount, "12.50");
        assert_eq!(c.amount, "9.9999");
        let all = list(root, None).unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].id, c.id);
        let totals = totals(&all).unwrap();
        assert_eq!(totals["USD"], 175_000);
        assert_eq!(format_amount(totals["USD"]), "17.50");
        assert_eq!(totals["CNY"], 99_999);
        let only = list(root, Some("test")).unwrap();
        assert_eq!(only.len(), 2);
        remove(root, b.id).unwrap();
        assert_eq!(list(root, Some("test")).unwrap().len(), 1);
        assert!(remove(root, 999).is_err());
        assert!(add(root, "test", "0", "USD", "2026-12-17", "").is_err());
        assert!(add(root, "test", "5", "US", "2026-12-17", "").is_err());
        assert!(add(root, "test", "5", "USD", "2026-13-01", "").is_err());
    }

    #[test]
    fn migrates_legacy_costs_json_into_transactional_store() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        std::fs::write(
            root.join("costs.json"),
            br#"{"version":1,"entries":[{"id":1,"server":"legacy","amount":"3.50","currency":"USD","date":"2026-12-01","note":"old"}]}"#,
        )
        .unwrap();
        let entries = list(root, Some("legacy")).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].amount, "3.50");
        assert!(!root.join("costs.json").exists());
        assert!(root.join("state.db").is_file());
        let added = add(root, "legacy", "1.25", "USD", "2026-12-02", "new").unwrap();
        assert_eq!(added.id, 2);
        assert_eq!(list(root, Some("legacy")).unwrap().len(), 2);
    }
}
