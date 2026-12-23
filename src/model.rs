//! Data model, money helpers and file storage. No GUI code lives here.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// File size (bytes) at which the app shows a gentle warning.
pub const WARN_BYTES: u64 = 2 * 1024 * 1024;
/// File size (bytes) at which the app shows a strong warning.
pub const STRONG_WARN_BYTES: u64 = 10 * 1024 * 1024;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Direction {
    /// The other person owes me money.
    #[default]
    TheyOweMe,
    /// I owe the other person money.
    IOweThem,
}

impl Direction {
    pub fn label(self) -> &'static str {
        match self {
            Direction::TheyOweMe => "They owe me",
            Direction::IOweThem => "I owe them",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum EntryKind {
    /// Money paid toward the loan: lowers the balance.
    Payment,
    /// Money added to what is owed: raises the balance.
    Charge,
}

impl EntryKind {
    pub fn label(self) -> &'static str {
        match self {
            EntryKind::Payment => "Payment",
            EntryKind::Charge => "Charge",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    pub id: u64,
    pub date: NaiveDate,
    pub kind: EntryKind,
    /// Always positive. Stored in cents to avoid rounding errors.
    pub amount_cents: i64,
    #[serde(default)]
    pub note: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Loan {
    pub id: u64,
    pub person: String,
    pub name: String,
    pub direction: Direction,
    /// None until the user types the first balance.
    pub starting_balance_cents: Option<i64>,
    pub starting_date: Option<NaiveDate>,
    #[serde(default)]
    pub entries: Vec<Entry>,
}

impl Loan {
    /// Current amount still owed on this loan.
    pub fn balance_cents(&self) -> i64 {
        let start = self.starting_balance_cents.unwrap_or(0);
        self.entries.iter().fold(start, |acc, e| match e.kind {
            EntryKind::Payment => acc - e.amount_cents,
            EntryKind::Charge => acc + e.amount_cents,
        })
    }

    /// Balance as seen from my side: positive means I am owed money.
    pub fn signed_balance_cents(&self) -> i64 {
        match self.direction {
            Direction::TheyOweMe => self.balance_cents(),
            Direction::IOweThem => -self.balance_cents(),
        }
    }

    /// Entries sorted by date (oldest first), each paired with the balance after it.
    pub fn history(&self) -> Vec<(&Entry, i64)> {
        let mut sorted: Vec<&Entry> = self.entries.iter().collect();
        sorted.sort_by_key(|e| (e.date, e.id));
        let mut running = self.starting_balance_cents.unwrap_or(0);
        sorted
            .into_iter()
            .map(|e| {
                match e.kind {
                    EntryKind::Payment => running -= e.amount_cents,
                    EntryKind::Charge => running += e.amount_cents,
                }
                (e, running)
            })
            .collect()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Data {
    pub version: u32,
    pub next_id: u64,
    pub loans: Vec<Loan>,
}

impl Default for Data {
    fn default() -> Self {
        Data { version: 1, next_id: 1, loans: Vec::new() }
    }
}

impl Data {
    pub fn new_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn add_loan(&mut self, person: &str, name: &str, direction: Direction) -> u64 {
        let id = self.new_id();
        self.loans.push(Loan {
            id,
            person: person.trim().to_string(),
            name: name.trim().to_string(),
            direction,
            starting_balance_cents: None,
            starting_date: None,
            entries: Vec::new(),
        });
        id
    }

    pub fn loan(&self, id: u64) -> Option<&Loan> {
        self.loans.iter().find(|l| l.id == id)
    }

    pub fn loan_mut(&mut self, id: u64) -> Option<&mut Loan> {
        self.loans.iter_mut().find(|l| l.id == id)
    }

    pub fn add_entry(
        &mut self,
        loan_id: u64,
        kind: EntryKind,
        amount_cents: i64,
        date: NaiveDate,
        note: &str,
    ) -> bool {
        let id = self.new_id();
        match self.loan_mut(loan_id) {
            Some(loan) => {
                loan.entries.push(Entry {
                    id,
                    date,
                    kind,
                    amount_cents,
                    note: note.trim().to_string(),
                });
                true
            }
            None => false,
        }
    }

    /// Loans grouped by person name (case-insensitive), sorted by name.
    pub fn people(&self) -> Vec<(String, Vec<&Loan>)> {
        let mut map: BTreeMap<String, (String, Vec<&Loan>)> = BTreeMap::new();
        for loan in &self.loans {
            let key = loan.person.to_lowercase();
            map.entry(key)
                .or_insert_with(|| (loan.person.clone(), Vec::new()))
                .1
                .push(loan);
        }
        map.into_values()
            .map(|(name, mut loans)| {
                loans.sort_by_key(|l| l.name.to_lowercase());
                (name, loans)
            })
            .collect()
    }

    pub fn person_names(&self) -> Vec<String> {
        self.people().into_iter().map(|(n, _)| n).collect()
    }
}

/// Net total across several loans, from my side: positive means I am owed.
pub fn net_total_cents(loans: &[&Loan]) -> i64 {
    loans.iter().map(|l| l.signed_balance_cents()).sum()
}

/// Parse "1,234.56", "$20", "20.5" into cents. Rejects negatives and more than 2 decimals.
pub fn parse_money(input: &str) -> Result<i64, String> {
    let cleaned: String = input
        .trim()
        .chars()
        .filter(|c| *c != '$' && *c != ',' && !c.is_whitespace())
        .collect();
    if cleaned.is_empty() {
        return Err("Enter an amount.".into());
    }
    if cleaned.starts_with('-') {
        return Err("Amount can't be negative.".into());
    }
    let (whole, frac) = match cleaned.split_once('.') {
        Some((w, f)) => (w, f),
        None => (cleaned.as_str(), ""),
    };
    if (whole.is_empty() && frac.is_empty())
        || !whole.chars().all(|c| c.is_ascii_digit())
        || !frac.chars().all(|c| c.is_ascii_digit())
    {
        return Err("That doesn't look like a number.".into());
    }
    if frac.len() > 2 {
        return Err("Use at most 2 decimal places.".into());
    }
    let whole_val: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().map_err(|_| "Amount is too large.".to_string())?
    };
    let frac_val: i64 = match frac.len() {
        0 => 0,
        1 => frac.parse::<i64>().unwrap() * 10,
        _ => frac.parse::<i64>().unwrap(),
    };
    whole_val
        .checked_mul(100)
        .and_then(|v| v.checked_add(frac_val))
        .ok_or_else(|| "Amount is too large.".to_string())
}

/// Format cents as "$1,234.56" (or "-$1,234.56").
pub fn format_money(cents: i64) -> String {
    let neg = cents < 0;
    let abs = cents.unsigned_abs();
    let whole = (abs / 100).to_string();
    let frac = abs % 100;
    let mut grouped = String::new();
    for (i, ch) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    format!("{}${}.{:02}", if neg { "-" } else { "" }, grouped, frac)
}

pub fn parse_date(input: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(input.trim(), "%Y-%m-%d")
        .map_err(|_| "Use the date format YYYY-MM-DD, for example 2026-12-17.".into())
}

/// Where the data file lives: ~/.local/share/money-owed/data.json on Linux.
pub fn default_data_path() -> PathBuf {
    directories::ProjectDirs::from("", "", "money-owed")
        .map(|d| d.data_dir().join("data.json"))
        .unwrap_or_else(|| PathBuf::from("money-owed-data.json"))
}

pub fn load(path: &Path) -> Result<Data, String> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text)
            .map_err(|e| format!("Could not read {}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Data::default()),
        Err(e) => Err(format!("Could not open {}: {e}", path.display())),
    }
}

/// Save safely: write a temp file, keep the old file as data.json.bak, then swap in.
/// Returns the new file size in bytes.
pub fn save(path: &Path, data: &Data) -> Result<u64, String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    }
    let json = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    {
        let mut f = fs::File::create(&tmp).map_err(|e| format!("Could not save: {e}"))?;
        f.write_all(json.as_bytes()).map_err(|e| format!("Could not save: {e}"))?;
        f.sync_all().ok();
    }
    if path.exists() {
        fs::copy(path, path.with_extension("json.bak")).ok();
    }
    fs::rename(&tmp, path).map_err(|e| format!("Could not save: {e}"))?;
    Ok(json.len() as u64)
}

pub fn file_size(path: &Path) -> u64 {
    fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

pub fn format_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        parse_date(s).unwrap()
    }

    #[test]
    fn parses_money() {
        assert_eq!(parse_money("12"), Ok(1200));
        assert_eq!(parse_money("$1,234.5"), Ok(123450));
        assert_eq!(parse_money(" 0.07 "), Ok(7));
        assert_eq!(parse_money(".5"), Ok(50));
        assert!(parse_money("").is_err());
        assert!(parse_money("-5").is_err());
        assert!(parse_money("1.234").is_err());
        assert!(parse_money("abc").is_err());
        assert!(parse_money(".").is_err());
        assert!(parse_money("99999999999999999999").is_err());
    }

    #[test]
    fn formats_money() {
        assert_eq!(format_money(0), "$0.00");
        assert_eq!(format_money(123456789), "$1,234,567.89");
        assert_eq!(format_money(-5005), "-$50.05");
        assert_eq!(format_money(100000), "$1,000.00");
    }

    #[test]
    fn balances_and_person_totals() {
        let mut data = Data::default();
        let car = data.add_loan("Bob", "Car", Direction::TheyOweMe);
        let tools = data.add_loan("bob", "Tools", Direction::IOweThem);
        data.loan_mut(car).unwrap().starting_balance_cents = Some(100000);
        data.loan_mut(tools).unwrap().starting_balance_cents = Some(20000);
        data.add_entry(car, EntryKind::Payment, 25000, d("2026-12-01"), "first");
        data.add_entry(car, EntryKind::Charge, 5000, d("2026-11-01"), "extra");
        assert_eq!(data.loan(car).unwrap().balance_cents(), 80000);

        let hist = data.loan(car).unwrap().history();
        assert_eq!(hist[0].0.kind, EntryKind::Charge); // sorted by date
        assert_eq!(hist[0].1, 105000);
        assert_eq!(hist[1].1, 80000);

        let people = data.people();
        assert_eq!(people.len(), 1, "names group case-insensitively");
        assert_eq!(net_total_cents(&people[0].1), 80000 - 20000);
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = std::env::temp_dir().join(format!("money-owed-test-{}", std::process::id()));
        let path = dir.join("data.json");
        let mut data = Data::default();
        let id = data.add_loan("Ann", "Rent", Direction::IOweThem);
        data.add_entry(id, EntryKind::Charge, 999, d("2026-12-17"), "note");
        let size = save(&path, &data).unwrap();
        assert!(size > 0);
        save(&path, &data).unwrap();
        assert!(path.with_extension("json.bak").exists());
        let loaded = load(&path).unwrap();
        assert_eq!(loaded.loans[0].entries[0].note, "note");
        assert_eq!(loaded.next_id, data.next_id);
        fs::remove_dir_all(dir).ok();
    }
}
