# AI Agent — Design Spec

**Date:** 2026-04-11
**Status:** Draft
**Scope:** LLM-powered AI player using AWS Bedrock Converse API. Library crate + standalone binary + CLI integration. Commentator deferred.
**Depends on:** Sub-project 1 (engine), Sub-project 2 (card database)

## Overview

An AI agent that plays MTG by receiving game state, reasoning about strategy, and selecting actions via AWS Bedrock's Converse API with tool use. The AI is a library crate (`mtg-ai`) used by both the CLI (`--ai p2`) and a standalone binary (AI-vs-AI mode). The LLM sees a text summary of the game state and picks from structured tool definitions representing legal actions.

## Architecture

```
mtg-ai (library crate)
├── ai_player.rs      — AiPlayer struct, choose_action() entry point
├── game_render.rs    — Render GameState to text summary for the LLM
├── legal_actions.rs  — Enumerate legal actions, convert to tool definitions
├── bedrock.rs        — AWS Bedrock Converse API client
└── config.rs         — AI configuration (model, region, etc.)

mtg-ai/src/bin/
└── ai_game.rs        — Standalone AI-vs-AI binary

mtg-cli
└── --ai flag         — integrates mtg-ai for AI players
```

## Flow Per AI Action

1. Game loop detects it's the AI player's turn (has priority or needs to declare attackers/blockers)
2. Call `AiPlayer::choose_action(&self, state: &GameState, player_id: PlayerId) -> Action`
3. Render game state to a text summary from the AI player's perspective
4. Enumerate all legal actions for this player in the current state
5. Convert legal actions to Bedrock tool definitions with descriptive names/parameters
6. Call Bedrock Converse API with:
   - System prompt: MTG rules context, strategy guidance, player identity
   - User message: game state text summary
   - Tools: legal action tool definitions
7. LLM returns tool_use (chosen action) + optional thinking (strategy reasoning)
8. Parse tool_use response into an `Action` enum value
9. If `show_thoughts` enabled, display the AI's reasoning
10. Return the `Action`

## Game State Rendering

`render_game_state(state, player_id) -> String` produces a text summary from the AI's perspective:

```
=== Your Status (Player 2) ===
Life: 20 | Mana Pool: 2G
Hand (3):
  - [82] Lightning Bolt — Instant, {R} — "Deal 3 damage to any target."
  - [84] Grizzly Bears — Creature, {1}{G}, 2/2
  - [87] Forest — Land

=== Battlefield ===
Your permanents:
  - [95] Forest (tapped)
  - [97] Forest
  - [99] Grizzly Bears 2/2 (summoning sick)

Opponent's permanents (Player 1):
  - [101] Forest
  - [103] Serra Angel 4/4 (Flying, Vigilance)

=== Opponent Info ===
Player 1: Life 20, Cards in hand: 5

=== Game State ===
Turn 3 — Your turn — Pre-combat Main Phase
Stack: (empty)
```

Key design decisions:
- Show full details of the AI's own hand (card text, costs, P/T)
- Show opponent's battlefield with stats but NOT their hand contents
- Show effective stats (after continuous effects) not base stats
- Include current phase/step to help with timing decisions
- Include the stack contents if non-empty

## Legal Action Enumeration

`enumerate_legal_actions(state, player_id) -> Vec<LegalAction>` builds the list of actions available right now:

```rust
pub struct LegalAction {
    pub action: Action,
    pub description: String,  // human-readable for the tool description
    pub tool_name: String,    // e.g., "cast_lightning_bolt"
}
```

Actions enumerated by game state:
- **Always:** `PassPriority`
- **Main phase, land plays remaining:** `PlayLand(id)` for each land in hand
- **Has mana ability permanents:** `ActivateAbility(id, idx)` for each untapped land (tap for mana)
- **Has affordable spells:** `CastSpell(id, targets)` for each spell the player can afford. For targeted spells, enumerate valid target combinations.
- **DeclareAttackers step, active player:** `DeclareAttackers(attackers)` — enumerate eligible creatures. The AI picks which to attack with.
- **DeclareBlockers step, defending player:** `DeclareBlockers(blockers)` — enumerate blocking options.
- **Prompt active:** `MakeChoice(choice)` — present the prompt options.

For targeted spells, we pre-enumerate the valid targets and present each as a separate tool: `cast_lightning_bolt_at_player_2`, `cast_lightning_bolt_at_grizzly_bears_99`, etc. This avoids the LLM needing to understand targeting rules.

## Bedrock Converse API

Using `aws-sdk-bedrockruntime` Rust crate.

```rust
pub struct BedrockClient {
    client: aws_sdk_bedrockruntime::Client,
    model_id: String,
}

impl BedrockClient {
    pub async fn converse(
        &self,
        system_prompt: &str,
        user_message: &str,
        tools: Vec<ToolDefinition>,
    ) -> Result<ConversationResponse, BedrockError>;
}

pub struct ConversationResponse {
    pub thinking: Option<String>,    // AI's reasoning
    pub tool_use: Option<ToolUse>,   // chosen action
    pub text: Option<String>,        // any text response
}

pub struct ToolUse {
    pub name: String,
    pub input: serde_json::Value,
}
```

Auth: standard AWS credential chain (env vars `AWS_ACCESS_KEY_ID`/`AWS_SECRET_ACCESS_KEY`/`AWS_REGION`, or `~/.aws/credentials`, or IAM role).

Default model: `us.anthropic.claude-sonnet-4-20250514-v1:0` (Claude Sonnet via Bedrock).

## System Prompt

The system prompt establishes the AI as an MTG player:

```
You are an expert Magic: The Gathering player. You are playing a game and must
choose actions to win.

Key rules:
- Play lands to generate mana (tap lands with the tap_for_mana tool before casting)
- Cast creatures and spells using your mana
- Attack with creatures to deal damage to your opponent
- Block opponent's attacking creatures to prevent damage
- Reduce your opponent's life to 0 to win

Strategy tips:
- Play a land every turn if you have one
- Tap lands for mana before casting spells
- Cast creatures when you have mana available
- Attack with creatures that won't die in combat
- Keep mana open for instants when passing priority

You are Player {N}. Choose the best action from the available tools.
```

## AiPlayer Interface

```rust
pub struct AiPlayer {
    client: BedrockClient,
    show_thoughts: bool,
}

impl AiPlayer {
    pub async fn new(config: AiConfig) -> Result<Self, Box<dyn Error>>;

    /// Choose an action for the given game state and player.
    pub async fn choose_action(
        &self,
        state: &GameState,
        player_id: PlayerId,
    ) -> Result<Action, Box<dyn Error>>;
}

pub struct AiConfig {
    pub model_id: String,
    pub region: String,
    pub show_thoughts: bool,
}
```

## CLI Integration

Add to `mtg-cli`:
- `--ai <players>` flag: comma-separated list of AI players, e.g., `--ai p2` or `--ai p1,p2`
- `--model <id>` flag: Bedrock model ID
- `--show-thoughts` flag: display AI reasoning
- `--region <region>` flag: AWS region (default: `us-east-1`)

The game loop checks if the acting player is AI. If yes, call `ai_player.choose_action()` instead of `input::get_player_action()`. Display the chosen action and optional thinking.

For mana tapping: the AI may need to tap multiple lands before casting a spell. The tool list includes `tap_for_mana` tools for each untapped land. The AI calls these in sequence (multiple Converse calls per "turn" — each tap is a separate action through `apply_action`).

## Standalone Binary

`mtg-ai` binary for AI-vs-AI games:

```bash
cargo run -p mtg-ai -- --model us.anthropic.claude-sonnet-4-20250514-v1:0 --show-thoughts --seed 42
```

Runs a full game with both players as AI. Displays game state and AI thoughts each turn. Useful for testing prompt quality and watching AI strategy evolve.

## Async Runtime

Bedrock API calls are async. The `mtg-ai` crate uses `tokio` for async runtime. The CLI's game loop becomes async when AI players are involved.

## New Dependencies

Workspace additions:
```toml
aws-config = "1"
aws-sdk-bedrockruntime = "1"
tokio = { version = "1", features = ["full"] }
```

## File Changes

### New crate
- `crates/mtg-ai/` — library + binary

### Modified
- `crates/mtg-cli/Cargo.toml` — add mtg-ai dependency, tokio
- `crates/mtg-cli/src/main.rs` — add --ai/--model/--show-thoughts flags, async game loop for AI players
- `Cargo.toml` — add mtg-ai to workspace, add new dependencies

## Test Strategy

- **Unit tests:** game_render produces correct text, legal_actions enumerates correctly for known states
- **Integration test:** mock Bedrock response, verify Action is parsed correctly
- **Manual test:** play against the AI, observe strategy quality

No automated Bedrock API tests in CI (requires credentials). Tests use mock responses.

## Success Criteria

1. AI can play a full game of MTG through the CLI (`--ai p2`)
2. AI taps lands for mana and casts spells correctly
3. AI attacks with creatures during combat
4. AI blocks when defending
5. AI-vs-AI games complete without errors (`--ai p1,p2`)
6. `--show-thoughts` displays AI reasoning
7. All existing engine tests continue to pass
