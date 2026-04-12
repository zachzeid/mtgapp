use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::{mpsc, Mutex};
use uuid::Uuid;

use mtg_cards::store::CardStore;
use mtg_types::action::Action;
use mtg_types::card::CardId;
use mtg_types::player::PlayerId;

use crate::protocol::ServerMessage;

pub type RoomCode = String;

pub struct RoomManager {
    rooms: Mutex<HashMap<RoomCode, Room>>,
    pub card_store: Arc<CardStore>,
}

pub struct Room {
    pub code: RoomCode,
    pub status: RoomStatus,
    pub players: Vec<PendingPlayer>,
    /// Sender half of the action channel once the game session has started.
    pub action_tx: Option<mpsc::UnboundedSender<(PlayerId, Action)>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomStatus {
    Waiting,
    Playing,
    Finished,
}

pub struct PendingPlayer {
    pub name: String,
    pub deck: Vec<CardId>,
    pub sender: mpsc::UnboundedSender<ServerMessage>,
}

impl RoomManager {
    pub fn new(card_store: Arc<CardStore>) -> Self {
        Self {
            rooms: Mutex::new(HashMap::new()),
            card_store,
        }
    }

    pub async fn create_room(&self) -> RoomCode {
        let code = generate_room_code();
        let room = Room {
            code: code.clone(),
            status: RoomStatus::Waiting,
            players: Vec::new(),
            action_tx: None,
        };
        self.rooms.lock().await.insert(code.clone(), room);
        code
    }

    pub async fn get_room_info(&self, code: &str) -> Option<RoomInfo> {
        let rooms = self.rooms.lock().await;
        rooms.get(code).map(|r| RoomInfo {
            code: r.code.clone(),
            status: r.status,
            players: r.players.iter().map(|p| p.name.clone()).collect(),
        })
    }

    pub async fn join_player(
        &self,
        code: &str,
        name: String,
        deck: Vec<CardId>,
    ) -> Result<
        (
            PlayerId,
            mpsc::UnboundedSender<ServerMessage>,
            mpsc::UnboundedReceiver<ServerMessage>,
        ),
        String,
    > {
        let mut rooms = self.rooms.lock().await;
        let room = rooms
            .get_mut(code)
            .ok_or_else(|| "Room not found".to_string())?;

        if room.status != RoomStatus::Waiting {
            return Err("Game already in progress".to_string());
        }
        if room.players.len() >= 2 {
            return Err("Room is full".to_string());
        }

        let player_id = PlayerId(room.players.len() as u8);
        let (tx, rx) = mpsc::unbounded_channel();
        room.players.push(PendingPlayer {
            name,
            deck,
            sender: tx.clone(),
        });

        Ok((player_id, tx, rx))
    }

    pub async fn start_game_if_ready(&self, code: &str) -> Option<GameStartInfo> {
        let mut rooms = self.rooms.lock().await;
        let room = rooms.get_mut(code)?;

        if room.players.len() < 2 || room.status != RoomStatus::Waiting {
            return None;
        }

        room.status = RoomStatus::Playing;

        // Create the action channel; store the sender in the room so WebSocket
        // handlers can forward player actions into the game session.
        let (action_tx, action_rx) = mpsc::unbounded_channel::<(PlayerId, Action)>();
        room.action_tx = Some(action_tx);

        // Extract player info
        let players: Vec<(String, Vec<CardId>, mpsc::UnboundedSender<ServerMessage>)> = room
            .players
            .drain(..)
            .map(|p| (p.name, p.deck, p.sender))
            .collect();

        Some(GameStartInfo {
            code: code.to_string(),
            players,
            action_rx,
        })
    }

    /// Clone the action sender for the room, if the game session has started.
    pub async fn get_action_tx(
        &self,
        code: &str,
    ) -> Option<mpsc::UnboundedSender<(PlayerId, Action)>> {
        let rooms = self.rooms.lock().await;
        rooms.get(code).and_then(|r| r.action_tx.clone())
    }

    pub async fn finish_room(&self, code: &str) {
        let mut rooms = self.rooms.lock().await;
        if let Some(room) = rooms.get_mut(code) {
            room.status = RoomStatus::Finished;
        }
    }
}

pub struct GameStartInfo {
    pub code: String,
    pub players: Vec<(String, Vec<CardId>, mpsc::UnboundedSender<ServerMessage>)>,
    pub action_rx: mpsc::UnboundedReceiver<(PlayerId, Action)>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct RoomInfo {
    pub code: String,
    pub status: RoomStatus,
    pub players: Vec<String>,
}

fn generate_room_code() -> String {
    let uuid = Uuid::new_v4();
    uuid.to_string()[..6].to_uppercase()
}
