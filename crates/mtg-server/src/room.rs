use mtg_cards::store::CardStore;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

pub struct RoomManager {
    rooms: Mutex<HashMap<String, Room>>,
    pub card_store: Arc<CardStore>,
}

pub struct Room {
    pub code: String,
    pub status: RoomStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomStatus {
    Waiting,
    Playing,
    Finished,
}

impl RoomManager {
    pub fn new(card_store: Arc<CardStore>) -> Self {
        Self {
            rooms: Mutex::new(HashMap::new()),
            card_store,
        }
    }
}
