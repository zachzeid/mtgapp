use crate::room::RoomManager;
use axum::Router;
use std::sync::Arc;

pub fn ws_routes(_room_manager: Arc<RoomManager>) -> Router {
    Router::new()
    // Stub — WebSocket routes added in next task
}
