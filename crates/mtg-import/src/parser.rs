// Parser stub — will be implemented in next task
use mtg_types::card::Card;
use mtg_types::metadata::CardMetadata;
use std::path::Path;

pub fn parse_all_printings(
    _path: &Path,
) -> Result<(Vec<Card>, Vec<CardMetadata>), Box<dyn std::error::Error>> {
    todo!("Parser implementation coming in next task")
}
