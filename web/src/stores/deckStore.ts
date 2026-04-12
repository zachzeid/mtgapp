import { create } from 'zustand'
import type { SavedDeck } from '../types/game'

interface DeckState {
  currentDeck: SavedDeck
  savedDecks: SavedDeck[]
  addCard: (name: string) => void
  removeCard: (name: string) => void
  setDeck: (name: string, cards: string[], format: string, commander?: string) => void
  setDeckName: (name: string) => void
  saveDeck: () => void
  loadDeck: (index: number) => void
  deleteDeck: (index: number) => void
  renameDeck: (index: number, newName: string) => void
  newDeck: () => void
  loadSavedDecks: () => void
}

const STORAGE_KEY = 'mtg-arena-decks'

const emptyDeck = (): SavedDeck => ({
  name: '',
  cards: [],
  format: 'standard',
  created: new Date().toISOString(),
})

function persistDecks(decks: SavedDeck[]) {
  localStorage.setItem(STORAGE_KEY, JSON.stringify(decks))
}

export const useDeckStore = create<DeckState>((set, get) => ({
  currentDeck: emptyDeck(),
  savedDecks: [],

  addCard: (name) =>
    set((s) => ({
      currentDeck: { ...s.currentDeck, cards: [...s.currentDeck.cards, name] },
    })),

  setDeck: (name, cards, format, commander?) =>
    set(() => ({
      currentDeck: { name, cards, format, created: new Date().toISOString(), commander },
    })),

  removeCard: (name) =>
    set((s) => {
      const idx = s.currentDeck.cards.indexOf(name)
      if (idx === -1) return s
      const cards = [...s.currentDeck.cards]
      cards.splice(idx, 1)
      return { currentDeck: { ...s.currentDeck, cards } }
    }),

  setDeckName: (name) =>
    set((s) => ({ currentDeck: { ...s.currentDeck, name } })),

  saveDeck: () => {
    const { currentDeck, savedDecks } = get()
    // If no name, generate one from the cards
    let deckToSave = currentDeck
    if (!deckToSave.name.trim()) {
      deckToSave = { ...deckToSave, name: generateDeckName(deckToSave) }
      set({ currentDeck: deckToSave })
    }
    const existing = savedDecks.findIndex((d) => d.name === deckToSave.name)
    const updated =
      existing >= 0
        ? savedDecks.map((d, i) => (i === existing ? deckToSave : d))
        : [...savedDecks, deckToSave]
    set({ savedDecks: updated })
    persistDecks(updated)
  },

  loadDeck: (index) => {
    const { savedDecks } = get()
    if (savedDecks[index]) {
      set({ currentDeck: { ...savedDecks[index] } })
    }
  },

  deleteDeck: (index) => {
    const { savedDecks, currentDeck } = get()
    const deleted = savedDecks[index]
    const updated = savedDecks.filter((_, i) => i !== index)
    set({ savedDecks: updated })
    persistDecks(updated)
    // If the deleted deck was loaded, clear it
    if (deleted && deleted.name === currentDeck.name) {
      set({ currentDeck: emptyDeck() })
    }
  },

  renameDeck: (index, newName) => {
    const { savedDecks, currentDeck } = get()
    if (!savedDecks[index]) return
    const oldName = savedDecks[index].name
    const updated = savedDecks.map((d, i) =>
      i === index ? { ...d, name: newName } : d
    )
    set({ savedDecks: updated })
    persistDecks(updated)
    // If the renamed deck is currently loaded, update the name
    if (currentDeck.name === oldName) {
      set({ currentDeck: { ...currentDeck, name: newName } })
    }
  },

  newDeck: () => set({ currentDeck: emptyDeck() }),

  loadSavedDecks: () => {
    try {
      const raw = localStorage.getItem(STORAGE_KEY)
      if (raw) {
        set({ savedDecks: JSON.parse(raw) })
      }
    } catch {
      // ignore
    }
  },
}))

/** Generate a deck name from its card contents */
function generateDeckName(deck: SavedDeck): string {
  const basicLands = ['Forest', 'Island', 'Mountain', 'Plains', 'Swamp']
  const colorMap: Record<string, string> = {
    Forest: 'Green',
    Island: 'Blue',
    Mountain: 'Red',
    Plains: 'White',
    Swamp: 'Black',
  }

  // Detect colors from lands
  const colors = new Set<string>()
  for (const card of deck.cards) {
    if (colorMap[card]) {
      colors.add(colorMap[card])
    }
  }

  // Find the most common non-land card
  const counts: Record<string, number> = {}
  for (const card of deck.cards) {
    if (!basicLands.includes(card)) {
      counts[card] = (counts[card] || 0) + 1
    }
  }
  const topCard = Object.entries(counts).sort((a, b) => b[1] - a[1])[0]

  const colorStr = colors.size > 0
    ? Array.from(colors).sort().join('/')
    : 'Colorless'

  const feature = topCard ? topCard[0] : 'Deck'

  return `${colorStr} ${feature}`
}
