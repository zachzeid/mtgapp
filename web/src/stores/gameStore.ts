import { create } from 'zustand'
import type { GameStateView } from '../types/game'

interface LogEntry {
  time: number
  message: string
  type: 'action' | 'opponent' | 'system' | 'error'
}

interface GameState {
  gameState: GameStateView | null
  previousState: GameStateView | null
  waiting: boolean
  waitingMessage: string
  error: string | null
  gameOver: boolean
  winner: string | null
  gameOverReason: string | null
  opponentActions: string[]
  gameLog: LogEntry[]

  setGameState: (state: GameStateView) => void
  setWaiting: (message: string) => void
  setError: (message: string) => void
  setGameOver: (winner: string | null, reason: string) => void
  addOpponentAction: (description: string) => void
  addLogEntry: (message: string, type: LogEntry['type']) => void
  reset: () => void
}

export type { LogEntry }

export const useGameStore = create<GameState>((set) => ({
  gameState: null,
  previousState: null,
  waiting: true,
  waitingMessage: 'Connecting...',
  error: null,
  gameOver: false,
  winner: null,
  gameOverReason: null,
  opponentActions: [],
  gameLog: [],

  setGameState: (state) =>
    set((s) => {
      // Detect changes between previous and new state for auto-logging
      const log = [...s.gameLog]
      const prev = s.gameState

      if (prev && state) {
        // Life changes
        if (state.your_life !== prev.your_life) {
          const diff = state.your_life - prev.your_life
          log.push({
            time: Date.now(),
            message: diff > 0 ? `You gained ${diff} life (${state.your_life})` : `You lost ${-diff} life (${state.your_life})`,
            type: 'system',
          })
        }
        if (state.opponent.life !== prev.opponent.life) {
          const diff = state.opponent.life - prev.opponent.life
          log.push({
            time: Date.now(),
            message: diff > 0 ? `${state.opponent.name} gained ${diff} life` : `${state.opponent.name} lost ${-diff} life`,
            type: 'system',
          })
        }

        // Hand size changes (card draw)
        if (state.your_hand.length > prev.your_hand.length) {
          const drawn = state.your_hand.length - prev.your_hand.length
          log.push({
            time: Date.now(),
            message: `You drew ${drawn} card${drawn > 1 ? 's' : ''}`,
            type: 'system',
          })
        }

        // Battlefield changes
        const prevBfIds = new Set(prev.battlefield.map(p => p.object_id))
        const newBfIds = new Set(state.battlefield.map(p => p.object_id))
        for (const perm of state.battlefield) {
          if (!prevBfIds.has(perm.object_id)) {
            log.push({
              time: Date.now(),
              message: `${perm.name} entered the battlefield (${perm.controller})`,
              type: 'system',
            })
          }
        }
        for (const perm of prev.battlefield) {
          if (!newBfIds.has(perm.object_id)) {
            log.push({
              time: Date.now(),
              message: `${perm.name} left the battlefield`,
              type: 'system',
            })
          }
        }

        // Phase changes
        if (state.phase !== prev.phase || state.step !== prev.step) {
          log.push({
            time: Date.now(),
            message: `Phase: ${state.phase} / ${state.step}`,
            type: 'system',
          })
        }

        // Turn changes
        if (state.turn_number !== prev.turn_number) {
          log.push({
            time: Date.now(),
            message: `— Turn ${state.turn_number} —`,
            type: 'system',
          })
        }
      }

      return {
        gameState: state,
        previousState: prev,
        waiting: false,
        error: null,
        gameLog: log.slice(-50), // keep last 50 entries
      }
    }),
  setWaiting: (message) => set({ waiting: true, waitingMessage: message }),
  setError: (message) =>
    set((s) => ({
      error: message,
      gameLog: [
        ...s.gameLog,
        { time: Date.now(), message: `Error: ${message}`, type: 'error' as const },
      ].slice(-50),
    })),
  setGameOver: (winner, reason) =>
    set((s) => ({
      gameOver: true,
      winner,
      gameOverReason: reason,
      gameLog: [
        ...s.gameLog,
        { time: Date.now(), message: `Game Over: ${winner || 'Draw'} — ${reason}`, type: 'system' as const },
      ],
    })),
  addOpponentAction: (description) =>
    set((s) => ({
      opponentActions: [...s.opponentActions.slice(-9), description],
      gameLog: [
        ...s.gameLog,
        { time: Date.now(), message: description, type: 'opponent' as const },
      ].slice(-50),
    })),
  addLogEntry: (message, type) =>
    set((s) => ({
      gameLog: [...s.gameLog, { time: Date.now(), message, type }].slice(-50),
    })),
  reset: () =>
    set({
      gameState: null,
      previousState: null,
      waiting: true,
      waitingMessage: 'Connecting...',
      error: null,
      gameOver: false,
      winner: null,
      gameOverReason: null,
      opponentActions: [],
      gameLog: [],
    }),
}))
