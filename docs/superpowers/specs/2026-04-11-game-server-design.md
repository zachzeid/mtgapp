# Game Server (Phase 1) — Design Spec

**Date:** 2026-04-11
**Status:** Draft
**Scope:** WebSocket game server with room codes, player-perspective state views, AI as a WebSocket client. Lobby browser and matchmaking deferred to Phase 2.
**Depends on:** Sub-project 1 (engine), Sub-project 2 (card database), Sub-project 4 (AI agent)

## Overview

A WebSocket game server that hosts MTG games. Players create rooms with codes, share them to invite opponents. The server runs the engine, validates actions, and broadcasts player-perspective views (no hidden information leaks). AI opponents connect as regular WebSocket clients. REST endpoints handle room management.

## Architecture

```
mtg-server (new crate, Axum)
├── REST API
│   ├── POST /api/rooms              — create a room
│   ├── GET  /api/rooms/{code}        — room info
│   └── POST /api/rooms/{code}/ai     — spawn AI client for this room
│
├── WebSocket
│   └── /ws/game/{code}              — game connection
│
├── Room Manager
│   └── HashMap<RoomCode, Room>       — active rooms
│
└── Game Session
    └── Runs engine, broadcasts views

mtg-ai (modified)
└── WebSocket client mode            — connects to server, plays as a client
```

## Room Lifecycle

1. **Create:** `POST /api/rooms` → returns `{ "code": "ABC123", "status": "waiting" }`
2. **Join:** Player connects to `ws://host/ws/game/ABC123`, sends `{ "type": "join", "player_name": "Alice" }`
3. **Wait:** Room holds players until 2 are connected
4. **Start:** When 2 players join, server creates the game, sends initial state to both
5. **Play:** Players send actions, server validates and broadcasts
6. **End:** Game over → server notifies both, room is cleaned up after a timeout

## Room Codes

6-character alphanumeric codes (e.g., "ABC123"). Generated randomly, checked for uniqueness. Case-insensitive.

## REST Endpoints

### POST /api/rooms

Request:
```json
{
  "player_name": "Alice",
  "format": "standard",
  "deck": ["Forest", "Forest", "Grizzly Bears", ...]
}
```

Response:
```json
{
  "code": "ABC123",
  "status": "waiting"
}
```

Deck is specified as card names. The server looks up CardIds from the CardStore.

### GET /api/rooms/{code}

Response:
```json
{
  "code": "ABC123",
  "status": "waiting",
  "players": ["Alice"],
  "format": "standard"
}
```

Status values: `waiting`, `playing`, `finished`.

### POST /api/rooms/{code}/ai

Spawns an AI WebSocket client that connects to this room.

Request:
```json
{
  "model": "us.anthropic.claude-sonnet-4-20250514-v1:0",
  "region": "us-east-1"
}
```

Response:
```json
{
  "status": "ai_joining"
}
```

The server starts a tokio task that runs the AI WebSocket client connecting to the same room.

## WebSocket Protocol

All messages are JSON with a `type` field.

### Client → Server

```json
{ "type": "join", "player_name": "Bob", "deck": ["Forest", ...] }
```

```json
{ "type": "action", "action": { "PassPriority": null } }
{ "type": "action", "action": { "PlayLand": 95 } }
{ "type": "action", "action": { "CastSpell": [82, [{"Player": 1}]] } }
{ "type": "action", "action": { "DeclareAttackers": [[95, {"Player": 1}]] } }
{ "type": "action", "action": { "DeclareBlockers": [] } }
{ "type": "action", "action": { "ActivateAbility": [95, 0, []] } }
```

The `action` field uses the same serde serialization as `mtg_types::action::Action`. The server deserializes it directly.

### Server → Client

**Game state (sent after each action):**
```json
{
  "type": "game_state",
  "state": {
    "your_player_index": 0,
    "your_life": 20,
    "your_hand": [
      { "object_id": 82, "name": "Lightning Bolt", "mana_cost": "{R}", "type_line": "Instant", "oracle_text": "Deal 3 damage to any target.", "power": null, "toughness": null, "keywords": [] }
    ],
    "your_mana_pool": { "white": 0, "blue": 0, "black": 0, "red": 1, "green": 0, "colorless": 0 },
    "your_library_size": 33,
    "your_graveyard": [],
    "opponent": {
      "name": "Bob",
      "life": 20,
      "hand_size": 5,
      "library_size": 33,
      "graveyard": []
    },
    "battlefield": [
      { "object_id": 95, "name": "Forest", "controller": "you", "tapped": true, "power": null, "toughness": null, "keywords": [], "summoning_sick": false, "damage_marked": 0 }
    ],
    "stack": [],
    "turn_number": 3,
    "phase": "PreCombatMain",
    "step": "Main",
    "active_player": "you",
    "priority_holder": "you",
    "legal_actions": [
      { "tool_name": "pass_priority", "description": "Pass priority", "action": { "PassPriority": null } },
      { "tool_name": "tap_forest_97", "description": "Tap Forest [97] for mana", "action": { "ActivateAbility": [97, 0, []] } }
    ],
    "combat": null,
    "game_over": false,
    "winner": null
  }
}
```

**Waiting for opponent:**
```json
{ "type": "waiting", "message": "Waiting for opponent to join..." }
```

**Action result (error):**
```json
{ "type": "error", "message": "insufficient mana to pay cost" }
```

**Opponent action notification:**
```json
{ "type": "opponent_action", "description": "Bob played Forest" }
```

**Game over:**
```json
{ "type": "game_over", "winner": "Alice", "reason": "opponent life reached 0" }
```

## Player-Perspective View

The server generates a view for each player that:
- Shows full details of their own hand (card text, costs, P/T)
- Shows only hand SIZE of opponents (not contents)
- Shows the full battlefield with effective stats (after continuous effects)
- Labels permanents as "you" or opponent name for the controller
- Shows the stack
- Shows legal actions (reuses `legal_actions::enumerate_legal_actions` from mtg-ai)
- Shows combat state if in combat
- Indicates who has priority ("you" or opponent name)

This reuses logic from `mtg-ai/game_render.rs` and `mtg-ai/legal_actions.rs` but outputs structured JSON instead of text.

## Game Session

The server maintains a `GameSession` per room:

```rust
struct GameSession {
    state: GameState,
    players: Vec<PlayerConnection>,
    card_store: Arc<CardStore>,
}

struct PlayerConnection {
    player_id: PlayerId,
    name: String,
    sender: mpsc::Sender<ServerMessage>,
}
```

When an action arrives:
1. Deserialize the `Action` from JSON
2. Verify it's from the player who has priority
3. Call `apply_action(&state, player_id, &action)`
4. If Ok: update state, broadcast new views to both players
5. If Err: send error message to the acting player

## AI WebSocket Client

Add to `mtg-ai` crate:

```rust
pub async fn run_ai_websocket_client(
    server_url: &str,
    room_code: &str,
    config: AiConfig,
    deck: Vec<String>,  // card names
) -> Result<(), Box<dyn Error>>;
```

This function:
1. Connects to `ws://{server_url}/ws/game/{room_code}`
2. Sends `join` message with deck
3. Receives `game_state` messages
4. Reconstructs enough state from the view to call `AiPlayer::choose_action`
5. Sends `action` messages back

The AI client needs to reconstruct a partial `GameState` from the server's view. Since the view includes `legal_actions` with pre-built `Action` values, the AI can pick from those directly — it doesn't need a full GameState. The flow becomes:
1. Receive game_state with legal_actions
2. Send the game state text + legal actions to Bedrock (same as current AI flow)
3. Pick a tool → find the matching legal_action → send the action back

## Server State Management

The server uses `Arc<Mutex<HashMap<RoomCode, Room>>>` for room management. Each room has its own tokio task for the game loop.

```rust
struct Room {
    code: String,
    status: RoomStatus,
    format: Format,
    players: Vec<PendingPlayer>,
    game_task: Option<JoinHandle<()>>,
}

enum RoomStatus {
    Waiting,
    Playing,
    Finished,
}

struct PendingPlayer {
    name: String,
    deck: Vec<CardId>,
    sender: mpsc::Sender<ServerMessage>,
    receiver: mpsc::Receiver<ClientMessage>,
}
```

## New Dependencies

Workspace additions:
```toml
axum = { version = "0.8", features = ["ws"] }
tower-http = { version = "0.6", features = ["cors"] }
```

The `mtg-ai` crate also needs a WebSocket client:
```toml
tokio-tungstenite = "0.26"
```

## File Structure

```
crates/mtg-server/
├── Cargo.toml
└── src/
    ├── main.rs           — Axum server startup, route configuration
    ├── routes.rs         — REST endpoint handlers
    ├── websocket.rs      — WebSocket upgrade and message handling
    ├── room.rs           — Room and RoomManager
    ├── session.rs        — GameSession (runs the engine)
    ├── views.rs          — Player-perspective view generation
    └── protocol.rs       — Message types (ClientMessage, ServerMessage)

crates/mtg-ai/
└── src/
    └── ws_client.rs      — NEW: WebSocket client for AI opponent
```

## Test Strategy

- **Unit tests:** view generation produces correct JSON, room code generation, message serialization
- **Integration test:** start server in test, connect two WebSocket clients, play a scripted game
- **Manual test:** start server, open two browser tabs (or curl + wscat), play against each other or AI

## Success Criteria

1. Server starts and accepts WebSocket connections
2. Room creation via REST returns a room code
3. Two WebSocket clients can join and play a full game
4. Each client receives only their perspective (no opponent hand contents)
5. Legal actions are included in the state view
6. AI opponent connects as a WebSocket client and plays
7. Game over is properly detected and reported
8. All existing engine/AI tests continue to pass
