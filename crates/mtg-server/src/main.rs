#![allow(dead_code)]

mod card_routes;
mod protocol;
mod room;
mod routes;
mod session;
mod views;
mod websocket;

use std::sync::Arc;

use axum::Router;
use tower_http::cors::CorsLayer;

use room::RoomManager;

#[tokio::main]
async fn main() {
    let card_store = load_card_store();
    let room_manager = Arc::new(RoomManager::new(card_store));

    let app = Router::new()
        .merge(routes::api_routes(room_manager.clone()))
        .merge(websocket::ws_routes(room_manager.clone()))
        .merge(card_routes::card_routes(room_manager))
        .layer(CorsLayer::permissive());

    let addr = "0.0.0.0:8080";
    println!("MTG Arena Server starting on {}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

fn load_card_store() -> Arc<mtg_cards::store::CardStore> {
    let cache_path = std::path::Path::new("data/cards.bin");
    if cache_path.exists() {
        match mtg_cards::store::CardStore::load_from_cache(cache_path) {
            Ok(store) => {
                println!("Loaded {} cards from cache", store.len());
                return Arc::new(store);
            }
            Err(e) => {
                eprintln!("Failed to load card cache: {}. Using test cards.", e);
            }
        }
    } else {
        println!("No card cache found. Using test cards.");
    }

    // Fallback: create a CardStore-like wrapper from test cards
    // For now, just panic — require the cache
    panic!("Card cache not found at data/cards.bin. Run ./scripts/import-cards.sh first.");
}
