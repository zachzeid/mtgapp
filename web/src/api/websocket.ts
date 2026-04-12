import type { GameStateView } from '../types/game'

type ServerMessage =
  | { type: 'waiting'; message: string }
  | { type: 'game_state'; state: GameStateView }
  | { type: 'error'; message: string }
  | { type: 'opponent_action'; description: string }
  | { type: 'game_over'; winner: string | null; reason: string }

export class GameConnection {
  private ws: WebSocket | null = null
  private handlers: {
    onGameState?: (state: GameStateView) => void
    onWaiting?: (message: string) => void
    onError?: (message: string) => void
    onOpponentAction?: (description: string) => void
    onGameOver?: (winner: string | null, reason: string) => void
    onDisconnect?: () => void
  } = {}

  connect(roomCode: string) {
    const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
    const wsUrl = `${protocol}//${window.location.host}/ws/game/${roomCode}`
    this.ws = new WebSocket(wsUrl)

    this.ws.onmessage = (event) => {
      try {
        const msg: ServerMessage = JSON.parse(event.data)
        switch (msg.type) {
          case 'game_state':
            this.handlers.onGameState?.(msg.state)
            break
          case 'waiting':
            this.handlers.onWaiting?.(msg.message)
            break
          case 'error':
            this.handlers.onError?.(msg.message)
            break
          case 'opponent_action':
            this.handlers.onOpponentAction?.(msg.description)
            break
          case 'game_over':
            this.handlers.onGameOver?.(msg.winner, msg.reason)
            break
        }
      } catch (e) {
        console.error('Failed to parse server message:', e)
      }
    }

    this.ws.onclose = () => {
      this.handlers.onDisconnect?.()
    }
  }

  sendJoin(playerName: string, deck: string[]) {
    this.send({ type: 'join', player_name: playerName, deck })
  }

  sendAction(action: any) {
    this.send({ type: 'action', action })
  }

  onGameState(cb: (state: GameStateView) => void) { this.handlers.onGameState = cb }
  onWaiting(cb: (message: string) => void) { this.handlers.onWaiting = cb }
  onError(cb: (message: string) => void) { this.handlers.onError = cb }
  onOpponentAction(cb: (desc: string) => void) { this.handlers.onOpponentAction = cb }
  onGameOver(cb: (winner: string | null, reason: string) => void) { this.handlers.onGameOver = cb }
  onDisconnect(cb: () => void) { this.handlers.onDisconnect = cb }

  disconnect() {
    this.ws?.close()
    this.ws = null
  }

  private send(data: any) {
    if (this.ws?.readyState === WebSocket.OPEN) {
      this.ws.send(JSON.stringify(data))
    }
  }
}
