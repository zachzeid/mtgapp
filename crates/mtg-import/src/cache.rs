// Binary cache stub
use mtg_types::card::Card;
use mtg_types::metadata::CardMetadata;
use std::path::Path;

pub fn write_cache(
    _path: &Path,
    _cards: &[Card],
    _metadata: &[CardMetadata],
) -> Result<(), Box<dyn std::error::Error>> {
    todo!("Cache writer implementation coming in next task")
}
