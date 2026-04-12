import { create } from 'zustand'
import type { SavedDeck } from '../types/game'

interface DeckState {
  currentDeck: SavedDeck
  savedDecks: SavedDeck[]
  addCard: (name: string) => void
  removeCard: (name: string) => void
  setDeck: (name: string, cards: string[], format: string) => void
  setDeckName: (name: string) => void
  saveDeck: () => void
  loadDeck: (index: number) => void
  newDeck: () => void
  loadSavedDecks: () => void
}

const STORAGE_KEY = 'mtg-arena-decks'

const emptyDeck = (): SavedDeck => ({
  name: 'New Deck',
  cards: [],
  format: 'standard',
  created: new Date().toISOString(),
})

export const useDeckStore = create<DeckState>((set, get) => ({
  currentDeck: emptyDeck(),
  savedDecks: [],

  addCard: (name) =>
    set((s) => ({
      currentDeck: { ...s.currentDeck, cards: [...s.currentDeck.cards, name] },
    })),

  setDeck: (name, cards, format) =>
    set(() => ({
      currentDeck: { name, cards, format, created: new Date().toISOString() },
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
    const existing = savedDecks.findIndex((d) => d.name === currentDeck.name)
    const updated =
      existing >= 0
        ? savedDecks.map((d, i) => (i === existing ? currentDeck : d))
        : [...savedDecks, currentDeck]
    set({ savedDecks: updated })
    localStorage.setItem(STORAGE_KEY, JSON.stringify(updated))
  },

  loadDeck: (index) => {
    const { savedDecks } = get()
    if (savedDecks[index]) {
      set({ currentDeck: { ...savedDecks[index] } })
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
