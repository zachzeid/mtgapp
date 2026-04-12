//! AI WebSocket client — connects to the game server and plays as an AI opponent.

use futures_util::sink::SinkExt;
use futures_util::stream::StreamExt;
use tokio_tungstenite::{connect_async, tungstenite::Message};

use crate::ai_player::{AiPlayer, SYSTEM_PROMPT};
use crate::config::AiConfig;
use crate::legal_actions::LegalAction;

/// Run an AI player as a WebSocket client.
pub async fn run_ai_websocket_client(
    server_url: &str,
    room_code: &str,
    config: AiConfig,
    deck: Vec<String>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Wrapper to convert non-Send errors
    match run_ai_inner(server_url, room_code, config, deck).await {
        Ok(()) => Ok(()),
        Err(e) => Err(e.to_string().into()),
    }
}

async fn run_ai_inner(
    server_url: &str,
    room_code: &str,
    config: AiConfig,
    deck: Vec<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let url = format!("{}/ws/game/{}", server_url, room_code);
    println!("AI connecting to {}...", url);

    let (ws_stream, _) = connect_async(&url).await?;
    let (mut write, mut read) = ws_stream.split();

    // Send join message
    let join_msg = serde_json::json!({
        "type": "join",
        "player_name": "AI Player",
        "deck": deck
    });
    write
        .send(Message::Text(serde_json::to_string(&join_msg)?.into()))
        .await?;
    println!("AI joined room {}", room_code);

    let ai = AiPlayer::new(config).await?;

    // Main loop: receive state, choose action, send it
    while let Some(msg) = read.next().await {
        let msg = msg?;
        if let Message::Text(text) = msg {
            let server_msg: serde_json::Value = serde_json::from_str(&text)?;

            match server_msg.get("type").and_then(|t| t.as_str()) {
                Some("game_state") => {
                    let state = &server_msg["state"];

                    // Check if it's our turn (priority_holder == "you")
                    let priority = state.get("priority_holder").and_then(|p| p.as_str());

                    if priority != Some("you") {
                        continue;
                    }

                    // Get legal actions from the view
                    let legal_actions = state
                        .get("legal_actions")
                        .and_then(|la| la.as_array())
                        .cloned()
                        .unwrap_or_default();

                    if legal_actions.is_empty() {
                        continue;
                    }

                    // Build LegalAction list from the view's legal_actions
                    let legal: Vec<LegalAction> = legal_actions
                        .iter()
                        .filter_map(|la| {
                            let tool_name = la.get("tool_name")?.as_str()?.to_string();
                            let description = la.get("description")?.as_str()?.to_string();
                            let action: mtg_types::action::Action =
                                serde_json::from_value(la.get("action")?.clone()).ok()?;
                            Some(LegalAction {
                                action,
                                tool_name,
                                description,
                            })
                        })
                        .collect();

                    if legal.is_empty() {
                        continue;
                    }

                    // If only option is pass, just pass without calling the LLM
                    if legal.len() == 1 {
                        let action_msg = serde_json::json!({
                            "type": "action",
                            "action": legal[0].action
                        });
                        write
                            .send(Message::Text(serde_json::to_string(&action_msg)?.into()))
                            .await?;
                        continue;
                    }

                    // Build text summary for the LLM from the view
                    let game_text = format_view_as_text(state);

                    // Call the LLM
                    let response = ai
                        .client_ref()
                        .converse(SYSTEM_PROMPT, &game_text, &legal)
                        .await;

                    let chosen_action = match response {
                        Ok(resp) => {
                            if let Some(ref thinking) = resp.text {
                                if ai.show_thoughts {
                                    println!("  AI thinks: {}", thinking);
                                }
                            }
                            if let Some(tool_use) = resp.tool_use {
                                legal
                                    .iter()
                                    .find(|la| la.tool_name == tool_use.name)
                                    .map(|la| la.action.clone())
                            } else {
                                None
                            }
                        }
                        Err(e) => {
                            eprintln!("  AI error: {}", e);
                            None
                        }
                    };

                    let action = chosen_action.unwrap_or(mtg_types::action::Action::PassPriority);
                    let action_msg = serde_json::json!({
                        "type": "action",
                        "action": action
                    });
                    write
                        .send(Message::Text(serde_json::to_string(&action_msg)?.into()))
                        .await?;
                }
                Some("game_over") => {
                    let winner = server_msg
                        .get("winner")
                        .and_then(|w| w.as_str())
                        .unwrap_or("unknown");
                    println!("Game over! Winner: {}", winner);
                    break;
                }
                Some("error") => {
                    let msg = server_msg
                        .get("message")
                        .and_then(|m| m.as_str())
                        .unwrap_or("unknown error");
                    eprintln!("Server error: {}", msg);
                }
                Some("waiting") => {
                    let msg = server_msg
                        .get("message")
                        .and_then(|m| m.as_str())
                        .unwrap_or("");
                    println!("{}", msg);
                }
                _ => {}
            }
        }
    }

    Ok(())
}

fn format_view_as_text(state: &serde_json::Value) -> String {
    let mut text = String::new();

    text.push_str("=== Your Status ===\n");
    text.push_str(&format!(
        "Life: {}\n",
        state.get("your_life").and_then(|v| v.as_i64()).unwrap_or(0)
    ));

    // Hand
    if let Some(hand) = state.get("your_hand").and_then(|h| h.as_array()) {
        text.push_str(&format!("Hand ({}):\n", hand.len()));
        for card in hand {
            let name = card.get("name").and_then(|n| n.as_str()).unwrap_or("?");
            let cost = card.get("mana_cost").and_then(|c| c.as_str()).unwrap_or("");
            text.push_str(&format!("  - {} {}\n", name, cost));
        }
    }

    // Battlefield
    if let Some(battlefield) = state.get("battlefield").and_then(|b| b.as_array()) {
        text.push_str("\n=== Battlefield ===\n");
        for perm in battlefield {
            let name = perm.get("name").and_then(|n| n.as_str()).unwrap_or("?");
            let controller = perm
                .get("controller")
                .and_then(|c| c.as_str())
                .unwrap_or("?");
            let tapped = perm
                .get("tapped")
                .and_then(|t| t.as_bool())
                .unwrap_or(false);
            let tap_str = if tapped { " (tapped)" } else { "" };
            text.push_str(&format!("  - {} [{}]{}\n", name, controller, tap_str));
        }
    }

    // Opponent
    if let Some(opp) = state.get("opponent") {
        let name = opp
            .get("name")
            .and_then(|n| n.as_str())
            .unwrap_or("Opponent");
        let life = opp.get("life").and_then(|l| l.as_i64()).unwrap_or(0);
        let hand = opp.get("hand_size").and_then(|h| h.as_u64()).unwrap_or(0);
        text.push_str(&format!(
            "\n=== {} ===\nLife: {}, Cards in hand: {}\n",
            name, life, hand
        ));
    }

    // Turn info
    let phase = state.get("phase").and_then(|p| p.as_str()).unwrap_or("?");
    let step = state.get("step").and_then(|s| s.as_str()).unwrap_or("?");
    let turn = state
        .get("turn_number")
        .and_then(|t| t.as_u64())
        .unwrap_or(0);
    text.push_str(&format!("\nTurn {} — {} {}\n", turn, phase, step));

    text
}
