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
    #[serde(default = "default_format")]
    format: String,
    #[serde(default = "default_colors")]
    colors: String,
}

fn default_model() -> String {
    "us.anthropic.claude-sonnet-4-20250514-v1:0".to_string()
}
fn default_region() -> String {
    "us-east-1".to_string()
}
fn default_format() -> String {
    "standard".to_string()
}
fn default_colors() -> String {
    "R,G".to_string()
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

    // Build a deck for the AI by calling our own generate endpoint
    let deck: Vec<String> = {
        let url = format!(
            "http://127.0.0.1:8080/api/decks/generate?format={}&colors={}",
            req.format, req.colors
        );
        match reqwest::get(&url).await {
            Ok(resp) => {
                if let Ok(data) = resp.json::<serde_json::Value>().await {
                    data["cards"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|v| v.as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default()
                } else {
                    Vec::new()
                }
            }
            Err(_) => Vec::new(),
        }
    };

    if deck.is_empty() {
        eprintln!("Failed to generate AI deck, using fallback");
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }

    println!(
        "Generated {} card deck for AI in {} format",
        deck.len(),
        req.format
    );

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
