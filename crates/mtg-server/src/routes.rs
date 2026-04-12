use crate::room::RoomManager;
use axum::Router;
use std::sync::Arc;

pub fn api_routes(_room_manager: Arc<RoomManager>) -> Router {
    Router::new()
    // Stub — REST endpoints added in next task
}
