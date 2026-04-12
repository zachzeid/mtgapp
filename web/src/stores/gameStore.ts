import { create } from 'zustand'
import type { GameStateView } from '../types/game'

interface GameState {
  gameState: GameStateView | null
  waiting: boolean
  waitingMessage: string
  error: string | null
  gameOver: boolean
  winner: string | null
  gameOverReason: string | null
  opponentActions: string[]

  setGameState: (state: GameStateView) => void
  setWaiting: (message: string) => void
  setError: (message: string) => void
  setGameOver: (winner: string | null, reason: string) => void
  addOpponentAction: (description: string) => void
  reset: () => void
}

export const useGameStore = create<GameState>((set) => ({
  gameState: null,
  waiting: true,
  waitingMessage: 'Connecting...',
  error: null,
  gameOver: false,
  winner: null,
  gameOverReason: null,
  opponentActions: [],

  setGameState: (state) => set({ gameState: state, waiting: false, error: null }),
  setWaiting: (message) => set({ waiting: true, waitingMessage: message }),
  setError: (message) => set({ error: message }),
  setGameOver: (winner, reason) => set({ gameOver: true, winner, gameOverReason: reason }),
  addOpponentAction: (description) =>
    set((s) => ({ opponentActions: [...s.opponentActions.slice(-9), description] })),
  reset: () =>
    set({
      gameState: null,
      waiting: true,
      waitingMessage: 'Connecting...',
      error: null,
      gameOver: false,
      winner: null,
      gameOverReason: null,
      opponentActions: [],
    }),
}))
