use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};

use mtg_cards::store::CardQuery;
use mtg_types::card::{Card, CardId, CardType};
use mtg_types::color::Color;
use mtg_types::format::Format;

use crate::room::RoomManager;

pub fn card_routes(room_manager: Arc<RoomManager>) -> Router {
    Router::new()
        .route("/api/cards", get(search_cards))
        .route("/api/cards/autocomplete", get(autocomplete))
        .route("/api/decks/generate", get(generate_deck))
        .route("/api/sets", get(list_sets))
        .route("/api/cards/{id}", get(get_card))
        .route("/api/cards/{id}/printings", get(get_printings))
        .with_state(room_manager)
}

#[derive(Deserialize)]
struct SearchParams {
    name: Option<String>,
    #[serde(rename = "type")]
    card_type: Option<String>,
    color: Option<String>,
    format: Option<String>,
    set: Option<String>,
    max_cmc: Option<u32>,
    page: Option<usize>,
    limit: Option<usize>,
}

#[derive(Serialize)]
struct SearchResponse {
    cards: Vec<CardResponse>,
    total: usize,
    page: usize,
    limit: usize,
}

#[derive(Serialize)]
struct CardResponse {
    id: i64,
    name: String,
    mana_cost: String,
    cmc: u32,
    type_line: String,
    oracle_text: String,
    power: Option<i32>,
    toughness: Option<i32>,
    loyalty: Option<i32>,
    keywords: Vec<String>,
}

#[derive(Serialize)]
struct PrintingResponse {
    set_code: String,
    set_name: String,
    rarity: String,
    collector_number: String,
    artist: String,
    flavor_text: Option<String>,
    image_uri: Option<String>,
}

#[derive(Deserialize)]
struct AutocompleteParams {
    q: String,
}

#[derive(Serialize)]
struct AutocompleteResponse {
    suggestions: Vec<AutocompleteSuggestion>,
}

#[derive(Serialize)]
struct AutocompleteSuggestion {
    id: i64,
    name: String,
}

async fn search_cards(
    State(rm): State<Arc<RoomManager>>,
    Query(params): Query<SearchParams>,
) -> Json<SearchResponse> {
    let store = &rm.card_store;
    let page = params.page.unwrap_or(1).max(1);
    let limit = params.limit.unwrap_or(20).min(100);

    let query = CardQuery {
        name_contains: params.name,
        card_type: params.card_type.as_deref().and_then(parse_card_type),
        color: params.color.as_deref().and_then(parse_color),
        format: params.format.as_deref().and_then(parse_format),
        max_cmc: params.max_cmc,
    };

    let mut results: Vec<&Card> = store.search(&query);
    // Filter out Alchemy (A-) and other digital-only cards that lack Scryfall images
    results.retain(|c| !c.name.starts_with("A-"));

    // Filter by set if specified
    if let Some(ref set_code) = params.set {
        let set_lower = set_code.to_lowercase();
        results.retain(|card| {
            rm.card_store.get_metadata(card.id)
                .map(|metas| metas.iter().any(|m| m.set_code.to_lowercase() == set_lower))
                .unwrap_or(false)
        });
    }

    // Sort by name for consistent pagination
    results.sort_by(|a, b| a.name.cmp(&b.name));

    let total = results.len();
    let start = (page - 1) * limit;
    let page_results: Vec<CardResponse> = results
        .into_iter()
        .skip(start)
        .take(limit)
        .map(card_to_response)
        .collect();

    Json(SearchResponse {
        cards: page_results,
        total,
        page,
        limit,
    })
}

async fn get_card(
    State(rm): State<Arc<RoomManager>>,
    Path(id): Path<i64>,
) -> Result<Json<CardResponse>, StatusCode> {
    let card_id = CardId(id as u64);
    match rm.card_store.get(card_id) {
        Some(card) => Ok(Json(card_to_response(card))),
        None => Err(StatusCode::NOT_FOUND),
    }
}

async fn get_printings(
    State(rm): State<Arc<RoomManager>>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<PrintingResponse>>, StatusCode> {
    let card_id = CardId(id as u64);
    match rm.card_store.get_metadata(card_id) {
        Some(metas) => {
            let printings: Vec<PrintingResponse> = metas
                .iter()
                .map(|m| PrintingResponse {
                    set_code: m.set_code.clone(),
                    set_name: m.set_name.clone(),
                    rarity: format!("{:?}", m.rarity),
                    collector_number: m.collector_number.clone(),
                    artist: m.artist.clone(),
                    flavor_text: m.flavor_text.clone(),
                    image_uri: m.image_uri.clone(),
                })
                .collect();
            Ok(Json(printings))
        }
        None => Err(StatusCode::NOT_FOUND),
    }
}

async fn autocomplete(
    State(rm): State<Arc<RoomManager>>,
    Query(params): Query<AutocompleteParams>,
) -> Json<AutocompleteResponse> {
    let query = params.q.to_lowercase();
    if query.len() < 2 {
        return Json(AutocompleteResponse {
            suggestions: vec![],
        });
    }

    let mut suggestions: Vec<AutocompleteSuggestion> = rm
        .card_store
        .all_cards()
        .values()
        .filter(|card| !card.name.starts_with("A-") && card.name.to_lowercase().starts_with(&query))
        .take(10)
        .map(|card| AutocompleteSuggestion {
            id: card.id.0 as i64,
            name: card.name.clone(),
        })
        .collect();
    suggestions.sort_by(|a, b| a.name.cmp(&b.name));

    Json(AutocompleteResponse { suggestions })
}

#[derive(Deserialize)]
struct GenerateDeckParams {
    format: Option<String>,
    colors: Option<String>, // comma-separated: "R,G" or "W,U,B"
}

#[derive(Serialize)]
struct GeneratedDeck {
    name: String,
    format: String,
    cards: Vec<String>, // card names with duplicates
    card_count: usize,
}

async fn generate_deck(
    State(rm): State<Arc<RoomManager>>,
    Query(params): Query<GenerateDeckParams>,
) -> Json<GeneratedDeck> {
    let store = &rm.card_store;
    let format_str = params.format.as_deref().unwrap_or("standard");
    let _format = parse_format(format_str);

    // Parse requested colors
    let colors: Vec<Color> = params
        .colors
        .as_deref()
        .unwrap_or("R,G")
        .split(',')
        .filter_map(|s| parse_color(s.trim()))
        .collect();

    let is_commander = format_str.to_lowercase() == "commander";
    let deck_size: usize = if is_commander { 100 } else { 60 };
    let max_copies: usize = if is_commander { 1 } else { 4 };
    let land_count: usize = if is_commander { 38 } else { 24 };
    let spell_count = deck_size - land_count;

    let mut deck_cards: Vec<String> = Vec::new();

    // Find creatures and spells in the requested colors
    let mut candidates: Vec<&Card> = store
        .all_cards()
        .values()
        .filter(|card| {
            // Must have at least one of the requested colors in its identity
            // Or be colorless
            if card.mana_cost.symbols.is_empty() && !card.card_types.contains(&CardType::Land) {
                return false; // skip cards with no mana cost (except lands)
            }
            if card.is_land() {
                return false; // handle lands separately
            }
            // Check color identity matches
            let has_matching_color = colors.iter().any(|c| card.color_identity.contains(*c));
            let is_colorless = card.color_identity.is_empty();
            if !has_matching_color && !is_colorless {
                return false;
            }
            // Skip cards with very high CMC
            if card.mana_cost.cmc() > 7 {
                return false;
            }
            // Skip A- (Alchemy) and special cards
            if card.name.starts_with("A-") || card.name.contains("//") {
                return false;
            }
            true
        })
        .collect();

    // Sort by CMC for a reasonable curve
    candidates.sort_by_key(|c| c.mana_cost.cmc());

    // Pick spells with a mana curve distribution
    let mut spells_added = 0;
    let curve_targets = if is_commander {
        vec![(1, 8), (2, 12), (3, 12), (4, 10), (5, 8), (6, 6), (7, 6)]
    } else {
        vec![(1, 6), (2, 8), (3, 8), (4, 6), (5, 4), (6, 2)]
    };

    for (cmc, target) in &curve_targets {
        if spells_added >= spell_count {
            break;
        }
        let at_cmc: Vec<&&Card> = candidates
            .iter()
            .filter(|c| c.mana_cost.cmc() == *cmc as u32)
            .collect();

        let mut added_at_cmc = 0;
        for card in at_cmc {
            if spells_added >= spell_count || added_at_cmc >= *target {
                break;
            }
            let copies = max_copies.min(spell_count - spells_added);
            for _ in 0..copies {
                deck_cards.push(card.name.clone());
                spells_added += 1;
                added_at_cmc += 1;
                if added_at_cmc >= *target || spells_added >= spell_count {
                    break;
                }
            }
        }
    }

    // Fill remaining spell slots if needed
    for card in &candidates {
        if spells_added >= spell_count {
            break;
        }
        let existing = deck_cards.iter().filter(|n| **n == card.name).count();
        if existing < max_copies {
            let copies = (max_copies - existing).min(spell_count - spells_added);
            for _ in 0..copies {
                deck_cards.push(card.name.clone());
                spells_added += 1;
            }
        }
    }

    // Add basic lands for the requested colors
    let land_names: Vec<&str> = colors
        .iter()
        .map(|c| match c {
            Color::White => "Plains",
            Color::Blue => "Island",
            Color::Black => "Swamp",
            Color::Red => "Mountain",
            Color::Green => "Forest",
        })
        .collect();

    if !land_names.is_empty() {
        let per_land = land_count / land_names.len();
        let remainder = land_count % land_names.len();
        for (i, land_name) in land_names.iter().enumerate() {
            let count = per_land + if i < remainder { 1 } else { 0 };
            for _ in 0..count {
                deck_cards.push(land_name.to_string());
            }
        }
    }

    // Generate a name
    let color_names: Vec<&str> = colors
        .iter()
        .map(|c| match c {
            Color::White => "White",
            Color::Blue => "Blue",
            Color::Black => "Black",
            Color::Red => "Red",
            Color::Green => "Green",
        })
        .collect();
    let deck_name = format!("{} {} Deck", color_names.join("/"), format_str);

    let card_count = deck_cards.len();
    Json(GeneratedDeck {
        name: deck_name,
        format: format_str.to_string(),
        cards: deck_cards,
        card_count,
    })
}

#[derive(Serialize)]
struct SetInfo {
    code: String,
    name: String,
}

async fn list_sets(
    State(rm): State<Arc<RoomManager>>,
) -> Json<Vec<SetInfo>> {
    let mut sets: std::collections::HashMap<String, String> = std::collections::HashMap::new();

    // Iterate all cards and collect unique sets from metadata
    for card in rm.card_store.all_cards().values() {
        if let Some(metas) = rm.card_store.get_metadata(card.id) {
            for meta in metas {
                if !sets.contains_key(&meta.set_code) {
                    sets.insert(meta.set_code.clone(), meta.set_name.clone());
                }
            }
        }
    }

    let mut result: Vec<SetInfo> = sets.into_iter()
        .map(|(code, name)| SetInfo { code, name })
        .collect();
    result.sort_by(|a, b| a.name.cmp(&b.name));

    Json(result)
}

fn card_to_response(card: &Card) -> CardResponse {
    let cost_str: String = card
        .mana_cost
        .symbols
        .iter()
        .map(|s| match s {
            mtg_types::mana::ManaSymbol::Colored(c) => match c {
                Color::White => "{W}".to_string(),
                Color::Blue => "{U}".to_string(),
                Color::Black => "{B}".to_string(),
                Color::Red => "{R}".to_string(),
                Color::Green => "{G}".to_string(),
            },
            mtg_types::mana::ManaSymbol::Generic(n) => format!("{{{}}}", n),
            mtg_types::mana::ManaSymbol::Colorless(n) => format!("{{C{}}}", n),
            mtg_types::mana::ManaSymbol::X => "{X}".to_string(),
        })
        .collect();

    let mut type_parts = Vec::new();
    for st in &card.supertypes {
        type_parts.push(format!("{:?}", st));
    }
    for ct in &card.card_types {
        type_parts.push(format!("{:?}", ct));
    }
    if !card.subtypes.is_empty() {
        type_parts.push(format!("— {}", card.subtypes.join(" ")));
    }

    CardResponse {
        id: card.id.0 as i64,
        name: card.name.clone(),
        mana_cost: cost_str,
        cmc: card.mana_cost.cmc(),
        type_line: type_parts.join(" "),
        oracle_text: card.oracle_text.clone(),
        power: card.power,
        toughness: card.toughness,
        loyalty: card.loyalty,
        keywords: card.keywords.iter().map(|k| format!("{:?}", k)).collect(),
    }
}

fn parse_card_type(s: &str) -> Option<CardType> {
    match s.to_lowercase().as_str() {
        "land" => Some(CardType::Land),
        "creature" => Some(CardType::Creature),
        "instant" => Some(CardType::Instant),
        "sorcery" => Some(CardType::Sorcery),
        "enchantment" => Some(CardType::Enchantment),
        "artifact" => Some(CardType::Artifact),
        "planeswalker" => Some(CardType::Planeswalker),
        "battle" => Some(CardType::Battle),
        _ => None,
    }
}

fn parse_color(s: &str) -> Option<Color> {
    match s.to_uppercase().as_str() {
        "W" | "WHITE" => Some(Color::White),
        "U" | "BLUE" => Some(Color::Blue),
        "B" | "BLACK" => Some(Color::Black),
        "R" | "RED" => Some(Color::Red),
        "G" | "GREEN" => Some(Color::Green),
        _ => None,
    }
}

fn parse_format(s: &str) -> Option<Format> {
    match s.to_lowercase().as_str() {
        "standard" => Some(Format::Standard),
        "modern" => Some(Format::Modern),
        "pioneer" => Some(Format::Pioneer),
        "legacy" => Some(Format::Legacy),
        "vintage" => Some(Format::Vintage),
        "commander" => Some(Format::Commander),
        "pauper" => Some(Format::Pauper),
        _ => None,
    }
}
