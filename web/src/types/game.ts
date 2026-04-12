// Types matching the server's protocol

export interface CardView {
  object_id: number
  name: string
  mana_cost: string
  type_line: string
  oracle_text: string
  power: number | null
  toughness: number | null
  keywords: string[]
}

export interface ManaPoolView {
  white: number
  blue: number
  black: number
  red: number
  green: number
  colorless: number
}

export interface OpponentView {
  name: string
  life: number
  hand_size: number
  library_size: number
  graveyard: CardView[]
}

export interface PermanentView {
  object_id: number
  name: string
  controller: string
  tapped: boolean
  power: number | null
  toughness: number | null
  keywords: string[]
  summoning_sick: boolean
  damage_marked: number
}

export interface StackItemView {
  description: string
  controller: string
}

export interface LegalActionView {
  tool_name: string
  description: string
  action: any
}

export interface CombatView {
  attackers: AttackerView[]
}

export interface AttackerView {
  name: string
  object_id: number
  target: string
  blockers: string[]
}

export interface GameStateView {
  your_player_index: number
  your_life: number
  your_hand: CardView[]
  your_mana_pool: ManaPoolView
  your_library_size: number
  your_graveyard: CardView[]
  opponent: OpponentView
  battlefield: PermanentView[]
  stack: StackItemView[]
  turn_number: number
  phase: string
  step: string
  active_player: string
  priority_holder: string | null
  legal_actions: LegalActionView[]
  combat: CombatView | null
  game_over: boolean
  winner: string | null
}

// REST API types
export interface CardSearchResult {
  id: number
  name: string
  mana_cost: string
  cmc: number
  type_line: string
  oracle_text: string
  power: number | null
  toughness: number | null
  loyalty: number | null
  keywords: string[]
}

export interface SearchResponse {
  cards: CardSearchResult[]
  total: number
  page: number
  limit: number
}

export interface PrintingInfo {
  set_code: string
  set_name: string
  rarity: string
  collector_number: string
  artist: string
  flavor_text: string | null
  image_uri: string | null
}

export interface SavedDeck {
  name: string
  cards: string[]
  format: string
  created: string
  commander?: string
}
