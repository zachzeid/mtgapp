use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde::Serialize;

use crate::room::RoomManager;

pub fn api_routes(room_manager: Arc<RoomManager>) -> Router {
    Router::new()
        .route("/api/rooms", post(create_room))
        .route("/api/rooms/{code}", get(get_room))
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
