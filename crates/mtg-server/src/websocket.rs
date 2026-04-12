use std::sync::Arc;

use axum::{
    extract::{
        ws::{Message, WebSocket},
        Path, State, WebSocketUpgrade,
    },
    response::IntoResponse,
    routing::get,
    Router,
};
use futures_util::{SinkExt, StreamExt};

use crate::protocol::{ClientMessage, ServerMessage};
use crate::room::RoomManager;
use crate::session;

pub fn ws_routes(room_manager: Arc<RoomManager>) -> Router {
    Router::new()
        .route("/ws/game/{code}", get(ws_handler))
        .with_state(room_manager)
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    Path(code): Path<String>,
    State(room_manager): State<Arc<RoomManager>>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, code, room_manager))
}

async fn handle_socket(socket: WebSocket, code: String, room_manager: Arc<RoomManager>) {
    let (mut ws_sender, mut ws_receiver) = socket.split();

    // Wait for the join message
    let join_msg = match ws_receiver.next().await {
        Some(Ok(Message::Text(text))) => match serde_json::from_str::<ClientMessage>(&text) {
            Ok(ClientMessage::Join { player_name, deck }) => Some((player_name, deck)),
            _ => None,
        },
        _ => None,
    };

    let (player_name, deck_names) = match join_msg {
        Some(data) => data,
        None => {
            let err = ServerMessage::Error {
                message: "Expected join message".to_string(),
            };
            let _ = ws_sender
                .send(Message::Text(serde_json::to_string(&err).unwrap().into()))
                .await;
            return;
        }
    };

    // Resolve deck card names to CardIds
    let deck: Vec<mtg_types::card::CardId> = deck_names
        .iter()
        .filter_map(|name| {
            room_manager
                .card_store
                .find_by_name(name)
                .map(|card| card.id)
        })
        .collect();

    if deck.is_empty() {
        let err = ServerMessage::Error {
            message: "No valid cards in deck".to_string(),
        };
        let _ = ws_sender
            .send(Message::Text(serde_json::to_string(&err).unwrap().into()))
            .await;
        return;
    }

    // Join the room
    let (player_id, _tx, mut server_rx) = match room_manager
        .join_player(&code, player_name.clone(), deck)
        .await
    {
        Ok(data) => data,
        Err(e) => {
            let err = ServerMessage::Error { message: e };
            let _ = ws_sender
                .send(Message::Text(serde_json::to_string(&err).unwrap().into()))
                .await;
            return;
        }
    };

    // Notify waiting
    let waiting = ServerMessage::Waiting {
        message: format!("Joined as {}. Waiting for opponent...", player_name),
    };
    let _ = ws_sender
        .send(Message::Text(
            serde_json::to_string(&waiting).unwrap().into(),
        ))
        .await;

    // Check if game should start
    if let Some(start_info) = room_manager.start_game_if_ready(&code).await {
        // Start the game session in a background task
        let rm = room_manager.clone();
        let code_clone = code.clone();
        tokio::spawn(async move {
            session::run_game_session(start_info, rm.card_store.clone()).await;
            rm.finish_room(&code_clone).await;
        });
    }

    // Forward server messages to WebSocket
    let send_task = tokio::spawn(async move {
        while let Some(msg) = server_rx.recv().await {
            let json = serde_json::to_string(&msg).unwrap();
            if ws_sender.send(Message::Text(json.into())).await.is_err() {
                break;
            }
        }
    });

    // Read WebSocket messages and forward actions to the game session.
    let rm_recv = room_manager.clone();
    let code_recv = code.clone();
    let recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = ws_receiver.next().await {
            if let Message::Text(text) = msg {
                match serde_json::from_str::<ClientMessage>(&text) {
                    Ok(ClientMessage::Action { action }) => {
                        // Retrieve the action sender from the room (set once game starts).
                        if let Some(action_tx) = rm_recv.get_action_tx(&code_recv).await {
                            let _ = action_tx.send((player_id, action));
                        }
                    }
                    Ok(_) => {} // Ignore other client messages (e.g. duplicate Join)
                    Err(e) => eprintln!("Failed to parse client message: {}", e),
                }
            }
        }
    });

    // Wait for either task to finish
    tokio::select! {
        _ = send_task => {},
        _ = recv_task => {},
    }
}
