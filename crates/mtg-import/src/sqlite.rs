// SQLite writer stub
use mtg_types::card::Card;
use mtg_types::metadata::CardMetadata;
use std::path::Path;

pub fn write_to_sqlite(
    _path: &Path,
    _cards: &[Card],
    _metadata: &[CardMetadata],
) -> Result<(), Box<dyn std::error::Error>> {
    todo!("SQLite writer implementation coming in next task")
}
