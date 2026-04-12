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
        .filter(|card| card.name.to_lowercase().starts_with(&query))
        .take(10)
        .map(|card| AutocompleteSuggestion {
            id: card.id.0 as i64,
            name: card.name.clone(),
        })
        .collect();
    suggestions.sort_by(|a, b| a.name.cmp(&b.name));

    Json(AutocompleteResponse { suggestions })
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
