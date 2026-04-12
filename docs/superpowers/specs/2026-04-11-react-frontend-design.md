# React Frontend (Deck Builder + Game UI) — Design Spec

**Date:** 2026-04-11
**Status:** Draft
**Scope:** Vite + React + TypeScript SPA with deck builder and game board. Connects to mtg-server REST API and WebSocket.
**Depends on:** Sub-project 2 (card database REST API), Sub-project 3 (game server WebSocket)

## Overview

A single-page React app with hub-and-spoke navigation (MTGA style). Four screens: Home hub, Deck Builder, Play lobby, and Game Board. Uses real card art from Scryfall. Connects to the Rust server for card data (REST) and gameplay (WebSocket).

## Tech Stack

- **Vite** — build tool and dev server
- **React 19** + TypeScript
- **shadcn/ui** — accessible component primitives (buttons, dialogs, inputs, dropdowns)
- **Tailwind CSS v4** — utility-first styling with dark theme
- **React Router** — client-side routing
- **Zustand** — lightweight state management (game state, deck state)

## Project Structure

```
web/
├── index.html
├── package.json
├── vite.config.ts
├── tailwind.config.ts
├── tsconfig.json
├── components.json         — shadcn/ui config
├── public/
│   └── favicon.ico
└── src/
    ├── main.tsx            — entry point, router setup
    ├── App.tsx             — root layout
    ├── api/
    │   ├── cards.ts        — REST API client for card search/browse
    │   └── websocket.ts    — WebSocket connection manager
    ├── stores/
    │   ├── deckStore.ts    — deck building state (Zustand)
    │   └── gameStore.ts    — game state from WebSocket (Zustand)
    ├── types/
    │   └── game.ts         — TypeScript types matching server protocol
    ├── pages/
    │   ├── Home.tsx        — hub with Decks/Play/Collection cards
    │   ├── DeckBuilder.tsx — card browser + deck list
    │   ├── Play.tsx        — create/join room, select deck
    │   └── GameBoard.tsx   — full-screen game view
    ├── components/
    │   ├── ui/             — shadcn/ui components
    │   ├── CardImage.tsx   — card art from Scryfall (with fallback)
    │   ├── CardGrid.tsx    — filterable card grid
    │   ├── DeckList.tsx    — deck contents panel
    │   ├── ManaSymbols.tsx — render mana cost as colored symbols
    │   ├── Battlefield.tsx — game battlefield (your side + opponent)
    │   ├── Hand.tsx        — your hand of cards
    │   ├── GameInfo.tsx    — turn, phase, life totals, mana pool
    │   ├── Stack.tsx       — the stack display
    │   └── ActionBar.tsx   — pass, F6, concede buttons
    └── lib/
        └── utils.ts        — shared utilities
```

## Navigation — Hub-and-Spoke

Home screen with large clickable cards:
- **Decks** → Deck Builder page
- **Play** → Play lobby (create/join room)
- **Collection** → Card browser (read-only, no deck editing)

Back button on each page returns to hub. No persistent nav bar — each page is full-screen.

## Page: Home

Large centered cards on a dark background. Each card has an icon, title, and subtitle. Clicking navigates to the page. Minimal — just the three options plus a small footer with player info.

## Page: Deck Builder

### Layout
Side-by-side: card browser (left, ~65% width) and deck list (right, ~35% width).

### Card Browser (Left Panel)
- **Search bar** at top with autocomplete (calls `GET /api/cards/autocomplete?q=`)
- **Filter bar**: card type dropdown, color toggle buttons (WUBRG), CMC slider, format dropdown
- **Card grid**: responsive grid of card images. Each card shows:
  - Scryfall card art (via `CardImage` component)
  - Name overlay at bottom
  - Hover: shows full card details tooltip
  - Click: adds one copy to deck
- **Pagination**: infinite scroll or "Load more" button
- API: `GET /api/cards?name=&type=&color=&format=&page=&limit=20`

### Deck List (Right Panel)
- **Header**: deck name (editable), card count (e.g., "24/60")
- **Grouped list**: cards grouped by type (Creatures, Spells, Lands)
  - Each entry: "4x Lightning Bolt" with small card art thumbnail
  - Click to remove one copy
  - Hover to see full card
- **Mana curve bar chart**: visual mana curve at top of panel
- **Save/Load**: saves to localStorage. Load from a dropdown of saved decks.
- **Export**: copy deck as text list

### Card Images
`CardImage` component:
- Takes a `card_id` prop
- Fetches image URI from `GET /api/cards/{id}/printings` (first printing's `image_uri`)
- Caches image URIs in memory
- Falls back to a text card (name, cost, P/T, oracle text) if no image available
- Uses Scryfall's `normal` size (488×680) for grid, `small` (146×204) for deck list thumbnails

Scryfall image URLs follow the pattern: `https://cards.scryfall.io/normal/front/{a}/{b}/{uuid}.jpg`. Our `image_uri` field in CardMetadata stores this.

## Page: Play

### Create Game
- Select a saved deck from dropdown
- Choose opponent type: "vs Human" or "vs AI"
- Click "Create Room" → calls `POST /api/rooms` → shows room code
- For AI: also calls `POST /api/rooms/{code}/ai` to spawn the AI client

### Join Game
- Enter room code
- Select a saved deck
- Click "Join" → connects to `ws://server/ws/game/{code}`

### Waiting Screen
After creating/joining, show the room code prominently and "Waiting for opponent..." message. Transitions to game board when the server sends the first `game_state` message.

## Page: Game Board

### Layout (Classic MTGA — vertical)

```
┌──────────────────────────────────────────┐
│ Opponent: Life 20 | Hand: 5 | Lib: 28   │
├──────────────────────────────────────────┤
│                                          │
│         Opponent's Battlefield           │
│    (cards face-up, their permanents)     │
│                                          │
├──────────────────────────────────────────┤
│  Turn 5 — Pre-combat Main — Your Turn   │
├──────────────────────────────────────────┤
│                                          │
│          Your Battlefield                │
│    (your permanents, clickable)          │
│                                          │
├──────────────────────────────────────────┤
│  [ card ] [ card ] [ card ] [ card ]     │
│            Your Hand                     │
├──────────────────────────────────────────┤
│  [Pass] [F6] [Concede]  Mana: 2G 1R     │
└──────────────────────────────────────────┘
```

### Components

**Battlefield** — grid of card images for permanents. Tapped cards rotated 90°. Your permanents are clickable (to tap for mana or activate abilities). Opponent's permanents are non-interactive. Cards show P/T overlay for creatures, tapped state, damage markers, counters.

**Hand** — row of card images at bottom. Clickable to cast/play. Cards glow or highlight when they're legal to play (based on `legal_actions` from server). Hover shows full card text.

**GameInfo** — center divider showing: turn number, phase/step, who has priority, stack contents.

**Stack** — when non-empty, appears as a floating panel showing spells/abilities waiting to resolve.

**ActionBar** — bottom bar with:
- **Pass Priority** button (prominent, golden when it's your turn)
- **F6 Auto-Pass** button
- **Concede** button
- **Mana pool** display (colored mana symbols with counts)

### Interaction Flow

1. Server sends `game_state` with `legal_actions` via WebSocket
2. `gameStore` updates with the new state
3. Components re-render based on state
4. **If priority is "you"**: highlight legal actions
   - Lands in hand glow green (click to play)
   - Untapped lands on battlefield show tap icon (click to tap for mana)
   - Affordable spells glow (click to cast — if targeted, show target picker)
   - Pass button is golden/prominent
5. Player clicks an action → sends `{ "type": "action", "action": ... }` via WebSocket
6. Server responds with new `game_state` → cycle repeats

### Target Selection

When a player clicks a targeted spell (e.g., Lightning Bolt):
1. Show a "Choose target" overlay
2. Valid targets highlight (opponent portrait for player target, creatures glow for creature targets)
3. Click a target → send the `CastSpell` action with the target

### Combat

During DeclareAttackers step:
1. Eligible creatures glow with an "attack" indicator
2. Click creatures to select as attackers (they move forward visually)
3. Click "Confirm Attackers" button
4. During DeclareBlockers: defending player sees attacking creatures, clicks their own creatures to assign as blockers

### AI Thoughts

When `show_thoughts` is enabled and playing vs AI, the AI's reasoning appears in a collapsible chat-like panel on the side.

## WebSocket Connection

`websocket.ts` manages the connection:

```typescript
class GameConnection {
  private ws: WebSocket;
  
  connect(serverUrl: string, roomCode: string): void;
  sendJoin(playerName: string, deck: string[]): void;
  sendAction(action: Action): void;
  onGameState(callback: (state: GameStateView) => void): void;
  onError(callback: (message: string) => void): void;
  onGameOver(callback: (winner: string, reason: string) => void): void;
  disconnect(): void;
}
```

The `gameStore` (Zustand) holds the current `GameStateView` received from the server.

## REST API Client

`cards.ts` wraps the card REST endpoints:

```typescript
async function searchCards(params: SearchParams): Promise<SearchResponse>;
async function getCard(id: number): Promise<CardResponse>;
async function getCardPrintings(id: number): Promise<PrintingResponse[]>;
async function autocomplete(query: string): Promise<AutocompleteResponse>;
```

## TypeScript Types

Mirror the server's protocol types:

```typescript
interface GameStateView {
  your_player_index: number;
  your_life: number;
  your_hand: CardView[];
  your_mana_pool: ManaPoolView;
  your_library_size: number;
  your_graveyard: CardView[];
  opponent: OpponentView;
  battlefield: PermanentView[];
  stack: StackItemView[];
  turn_number: number;
  phase: string;
  step: string;
  active_player: string;
  priority_holder: string | null;
  legal_actions: LegalActionView[];
  combat: CombatView | null;
  game_over: boolean;
  winner: string | null;
}

interface LegalActionView {
  tool_name: string;
  description: string;
  action: any;  // JSON action to send back to server
}
```

## Deck Storage

Decks are stored in browser localStorage as JSON:

```typescript
interface SavedDeck {
  name: string;
  cards: string[];  // card names, with duplicates (e.g., ["Forest", "Forest", "Grizzly Bears"])
  format: string;
  created: string;  // ISO timestamp
}
```

No server-side deck persistence in this phase.

## Server Configuration

The frontend reads the server URL from:
1. `VITE_API_URL` environment variable (for production)
2. Falls back to `http://localhost:8080` (development)

Vite proxies `/api` and `/ws` to the Rust server in development.

## File Changes

### New
- `web/` — entire React project (Vite + React + TypeScript)

### Modified
- `.gitignore` — add `web/node_modules/`, `web/dist/`

### Unchanged
- All Rust crates — no changes needed

## Success Criteria

1. Home screen shows hub with Decks/Play/Collection
2. Deck builder browses real cards with Scryfall art
3. Deck builder search and filters work (name, type, color, CMC)
4. Decks save/load from localStorage
5. Play page creates rooms and shows room codes
6. Game board connects via WebSocket and shows live game state
7. Cards display with real Scryfall art
8. Player can play lands, tap for mana, cast spells by clicking
9. Combat declarations work (click attackers/blockers)
10. Game over is displayed correctly
11. AI opponent can be spawned and plays via WebSocket
