use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};

use crate::room::RoomManager;

pub fn api_routes(room_manager: Arc<RoomManager>) -> Router {
    Router::new()
        .route("/api/rooms", post(create_room))
        .route("/api/rooms/{code}", get(get_room))
        .route("/api/rooms/{code}/ai", post(spawn_ai))
        .with_state(room_manager)
}

#[derive(Serialize)]
struct CreateRoomResponse {
    code: String,
    status: String,
}

async fn create_room(State(room_manager): State<Arc<RoomManager>>) -> Json<CreateRoomResponse> {
    let code = room_manager.create_room().await;
    Json(CreateRoomResponse {
        code,
        status: "waiting".to_string(),
    })
}

async fn get_room(
    State(room_manager): State<Arc<RoomManager>>,
    Path(code): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    match room_manager.get_room_info(&code).await {
        Some(info) => Ok(Json(serde_json::to_value(info).unwrap())),
        None => Err(StatusCode::NOT_FOUND),
    }
}

#[derive(Deserialize)]
struct SpawnAiRequest {
    #[serde(default = "default_model")]
    model: String,
    #[serde(default = "default_region")]
    region: String,
}

fn default_model() -> String {
    "us.anthropic.claude-sonnet-4-20250514-v1:0".to_string()
}
fn default_region() -> String {
    "us-east-1".to_string()
}

#[derive(Serialize)]
struct SpawnAiResponse {
    status: String,
}

async fn spawn_ai(
    State(room_manager): State<Arc<RoomManager>>,
    Path(code): Path<String>,
    Json(req): Json<SpawnAiRequest>,
) -> Result<Json<SpawnAiResponse>, StatusCode> {
    // Verify room exists
    let room_info = room_manager.get_room_info(&code).await;
    if room_info.is_none() {
        return Err(StatusCode::NOT_FOUND);
    }

    // Build a default deck for the AI from the card store
    let deck: Vec<String> = {
        let store = &room_manager.card_store;
        let mut deck_names = Vec::new();
        // Simple deck: forests + basic creatures
        if let Some(card) = store.find_by_name("Forest") {
            for _ in 0..17 {
                deck_names.push(card.name.clone());
            }
        }
        if let Some(card) = store.find_by_name("Mountain") {
            for _ in 0..3 {
                deck_names.push(card.name.clone());
            }
        }
        if let Some(card) = store.find_by_name("Grizzly Bears") {
            for _ in 0..4 {
                deck_names.push(card.name.clone());
            }
        }
        if let Some(card) = store.find_by_name("Llanowar Elves") {
            for _ in 0..4 {
                deck_names.push(card.name.clone());
            }
        }
        if let Some(card) = store.find_by_name("Giant Spider") {
            for _ in 0..4 {
                deck_names.push(card.name.clone());
            }
        }
        if let Some(card) = store.find_by_name("Giant Growth") {
            for _ in 0..4 {
                deck_names.push(card.name.clone());
            }
        }
        if let Some(card) = store.find_by_name("Lightning Bolt") {
            for _ in 0..4 {
                deck_names.push(card.name.clone());
            }
        }
        // Pad to 40 with forests
        while deck_names.len() < 40 {
            deck_names.push("Forest".to_string());
        }
        deck_names
    };

    let code_clone = code.clone();
    let _model = req.model;
    let _region = req.region;

    // Spawn the AI in a dedicated OS thread (AiPlayer uses non-Send types internally)
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("Failed to create tokio runtime for AI");

        rt.block_on(async move {
            // Small delay to let the human player's WebSocket connect first
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;

            let config = mtg_ai::config::AiConfig {
                model_id: _model,
                region: _region,
                show_thoughts: false,
            };

            let server_url = "ws://127.0.0.1:8080";
            println!("Spawning AI client for room {}", code_clone);

            if let Err(e) =
                mtg_ai::ws_client::run_ai_websocket_client(server_url, &code_clone, config, deck)
                    .await
            {
                eprintln!("AI client error for room {}: {}", code_clone, e);
            }
        });
    });

    Ok(Json(SpawnAiResponse {
        status: "ai_joining".to_string(),
    }))
}
