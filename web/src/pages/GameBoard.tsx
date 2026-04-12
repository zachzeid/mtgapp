import { useEffect, useRef } from 'react'
import { Link, useParams } from 'react-router-dom'
import { GameConnection } from '../api/websocket'
import { useGameStore } from '../stores/gameStore'
import type { PermanentView, LegalActionView, ManaPoolView } from '../types/game'

function scryfallSmallUrl(name: string): string {
  let cleanName = name
  if (cleanName.startsWith('A-')) cleanName = cleanName.slice(2)
  if (cleanName.includes(' // ')) cleanName = cleanName.split(' // ')[0]
  return `https://api.scryfall.com/cards/named?fuzzy=${encodeURIComponent(cleanName)}&format=image&version=small`
}

export default function GameBoard() {
  const { roomCode } = useParams<{ roomCode: string }>()
  const connRef = useRef<GameConnection | null>(null)
  const {
    gameState,
    waiting,
    waitingMessage,
    error,
    gameOver,
    winner,
    gameOverReason,
    setGameState,
    setWaiting,
    setError,
    setGameOver,
    addOpponentAction,
    reset,
  } = useGameStore()

  useEffect(() => {
    if (!roomCode) return
    reset()

    const conn = new GameConnection()
    connRef.current = conn

    conn.onGameState(setGameState)
    conn.onWaiting(setWaiting)
    conn.onError(setError)
    conn.onGameOver(setGameOver)
    conn.onOpponentAction(addOpponentAction)

    conn.connect(roomCode)

    // Send join message
    const name = sessionStorage.getItem('mtg-player-name') || 'Player'
    const deckJson = sessionStorage.getItem('mtg-deck')
    const deck = deckJson
      ? JSON.parse(deckJson)
      : Array(20).fill('Forest')

    // Small delay to ensure WS is open
    setTimeout(() => conn.sendJoin(name, deck), 500)

    return () => {
      conn.disconnect()
    }
  }, [roomCode])

  const sendAction = (action: any) => {
    connRef.current?.sendAction(action)
  }

  // Waiting screen
  if (waiting) {
    return (
      <div className="min-h-screen bg-[#0a0a15] flex flex-col items-center justify-center gap-4">
        <div className="text-4xl animate-pulse">...</div>
        <div className="text-white text-xl">{waitingMessage}</div>
        {roomCode && (
          <div className="mt-4 text-center">
            <div className="text-gray-400 text-sm">Room Code:</div>
            <div className="text-3xl font-mono font-bold text-[#c9a227] tracking-widest">{roomCode}</div>
          </div>
        )}
        <Link to="/play" className="text-gray-400 hover:text-white mt-8">← Leave</Link>
      </div>
    )
  }

  // Game over screen
  if (gameOver) {
    return (
      <div className="min-h-screen bg-[#0a0a15] flex flex-col items-center justify-center gap-4">
        <div className="text-5xl">{winner === 'you' ? 'Victory!' : 'Defeat'}</div>
        <div className="text-3xl font-bold text-white">
          {winner === 'you' ? 'You Win!' : winner ? `${winner} Wins` : 'Game Over'}
        </div>
        {gameOverReason && <div className="text-gray-400">{gameOverReason}</div>}
        <Link to="/play" className="mt-8 px-6 py-2 bg-[#c9a227] text-black font-bold rounded hover:bg-[#d4ad2e]">
          Play Again
        </Link>
      </div>
    )
  }

  if (!gameState) return null

  const isMyTurn = gameState.priority_holder === 'you'
  const myPerms = gameState.battlefield.filter(p => p.controller === 'you')
  const oppPerms = gameState.battlefield.filter(p => p.controller !== 'you')

  // Find legal actions by category
  const findAction = (prefix: string): LegalActionView | undefined =>
    gameState.legal_actions.find(a => a.tool_name.startsWith(prefix))

  const passAction = findAction('pass_priority')
  const landActions = gameState.legal_actions.filter(a => a.tool_name.startsWith('play_land'))
  const tapActions = gameState.legal_actions.filter(a => a.tool_name.startsWith('tap_'))
  const castActions = gameState.legal_actions.filter(a => a.tool_name.startsWith('cast_'))
  const attackActions = gameState.legal_actions.filter(a =>
    a.tool_name.startsWith('attack_') || a.tool_name === 'declare_no_attackers'
  )
  const blockActions = gameState.legal_actions.filter(a =>
    a.tool_name.startsWith('block_') || a.tool_name === 'declare_no_blockers'
  )

  const isAttackStep = gameState.step === 'DeclareAttackers' && attackActions.length > 0
  const isBlockStep = gameState.step === 'DeclareBlockers' && blockActions.length > 0

  return (
    <div className="h-screen bg-[#0a0a15] text-white flex flex-col overflow-hidden">
      {/* Opponent info bar */}
      <div className="flex items-center justify-between px-4 py-2 bg-[#1a1a2e] border-b border-[#333]">
        <div className="flex items-center gap-3">
          <div className="bg-red-700 text-white px-3 py-0.5 rounded font-bold text-lg">{gameState.opponent.life}</div>
          <span className="font-bold">{gameState.opponent.name}</span>
        </div>
        <div className="flex gap-4 text-sm text-gray-400 items-center">
          <span>Hand: {gameState.opponent.hand_size}</span>
          {/* Opponent library */}
          <div className="flex items-center gap-1">
            <div className="w-[30px] h-[42px] bg-[#2a1a3e] border border-[#555] rounded text-[8px] flex items-center justify-center text-gray-400">
              {gameState.opponent.library_size}
            </div>
            <span className="text-[10px]">Library</span>
          </div>
          {/* Opponent graveyard */}
          <div className="flex items-center gap-1">
            <div className="w-[30px] h-[42px] bg-[#1a1a1a] border border-[#444] rounded text-[8px] flex items-center justify-center text-gray-500">
              {gameState.opponent.graveyard.length}
            </div>
            <span className="text-[10px]">GY</span>
          </div>
        </div>
      </div>

      {/* Opponent's battlefield */}
      <div className="flex-1 flex items-start justify-center gap-2 p-3 overflow-x-auto">
        {oppPerms.length === 0 ? (
          <div className="text-gray-600 mt-8">No permanents</div>
        ) : (
          oppPerms.map(p => (
            <PermanentCard key={p.object_id} perm={p} isOwn={false} />
          ))
        )}
      </div>

      {/* Turn info divider */}
      <div className="px-4 py-1.5 bg-[#15152a] border-y border-[#333] text-center text-sm">
        <span className="text-[#c9a227]">
          Turn {gameState.turn_number} — {gameState.phase} {gameState.step}
          {isMyTurn && ' — Your Priority'}
        </span>
        {gameState.stack.length > 0 && (
          <span className="ml-4 text-gray-400">
            Stack: {gameState.stack.map(s => s.description).join(', ')}
          </span>
        )}
      </div>

      {/* Your battlefield */}
      <div className="flex-1 flex items-end justify-center gap-2 p-3 overflow-x-auto">
        {myPerms.length === 0 ? (
          <div className="text-gray-600 mb-8">No permanents</div>
        ) : (
          myPerms.map(p => {
            const canTap = tapActions.some(a => a.action?.ActivateAbility?.[0] === p.object_id)
            return (
              <PermanentCard
                key={p.object_id}
                perm={p}
                isOwn={true}
                highlight={canTap}
                onClick={() => {
                  if (canTap) {
                    const tapAction = tapActions.find(a => a.action?.ActivateAbility?.[0] === p.object_id)
                    if (tapAction) sendAction(tapAction.action)
                  }
                }}
              />
            )
          })
        )}
      </div>

      {/* Combat actions */}
      {isAttackStep && isMyTurn && (
        <div className="px-4 py-2 bg-[#2a1a1a] border-t border-red-900 flex gap-2 items-center justify-center flex-wrap">
          <span className="text-red-400 text-sm font-bold mr-2">Declare Attackers:</span>
          {attackActions.map(a => (
            <button
              key={a.tool_name}
              onClick={() => sendAction(a.action)}
              className="px-3 py-1 bg-red-800 text-white text-sm rounded hover:bg-red-700"
            >
              {a.description}
            </button>
          ))}
        </div>
      )}

      {isBlockStep && isMyTurn && (
        <div className="px-4 py-2 bg-[#1a1a2a] border-t border-blue-900 flex gap-2 items-center justify-center flex-wrap">
          <span className="text-blue-400 text-sm font-bold mr-2">Declare Blockers:</span>
          {blockActions.map(a => (
            <button
              key={a.tool_name}
              onClick={() => sendAction(a.action)}
              className="px-3 py-1 bg-blue-800 text-white text-sm rounded hover:bg-blue-700"
            >
              {a.description}
            </button>
          ))}
        </div>
      )}

      {/* Your hand */}
      <div className="px-4 py-2 bg-[#1a1a2e] border-t border-[#333]">
        <div className="flex gap-1.5 justify-center overflow-x-auto pb-1">
          {gameState.your_hand.map(card => {
            const canPlay = landActions.some(a => a.action?.PlayLand === card.object_id)
            const canCast = castActions.some(a => {
              const id = a.action?.CastSpell?.[0]
              return id === card.object_id
            })
            const isPlayable = canPlay || canCast

            return (
              <div
                key={card.object_id}
                className={`relative w-[80px] h-[112px] rounded cursor-pointer transition-all duration-200 hover:-translate-y-3 hover:scale-105 animate-card-enter ${
                  isPlayable ? 'ring-2 ring-[#c9a227] animate-pulse-gold' : ''
                }`}
                title={`${card.name}\n${card.mana_cost}\n${card.oracle_text}`}
                onClick={() => {
                  if (canPlay) {
                    const action = landActions.find(a => a.action?.PlayLand === card.object_id)
                    if (action) sendAction(action.action)
                  } else if (canCast) {
                    const action = castActions.find(a => a.action?.CastSpell?.[0] === card.object_id)
                    if (action) sendAction(action.action)
                  }
                }}
              >
                <img
                  src={scryfallSmallUrl(card.name)}
                  alt={card.name}
                  className="w-full h-full rounded object-cover"
                  loading="lazy"
                  onError={(e) => {
                    (e.target as HTMLImageElement).style.display = 'none'
                    ;(e.target as HTMLImageElement).nextElementSibling?.classList.remove('hidden')
                  }}
                />
                <div className="hidden absolute inset-0 p-1 flex flex-col justify-between text-[8px] bg-[#1a1a2e] rounded border border-[#444]">
                  <div className="font-bold text-white truncate">{card.name}</div>
                  <div className="text-gray-400">{card.mana_cost}</div>
                  {card.power !== null && (
                    <div className="text-white text-right">{card.power}/{card.toughness}</div>
                  )}
                </div>
              </div>
            )
          })}
        </div>
      </div>

      {/* Action bar */}
      <div className="flex items-center justify-between px-4 py-2 bg-[#0f0f1a] border-t border-[#333]">
        {/* Left: your zones */}
        <div className="flex items-center gap-2">
          {/* Your library */}
          <div className="flex items-center gap-1" title="Library">
            <div className="w-[32px] h-[45px] bg-[#2a1a3e] border border-[#555] rounded text-[9px] flex items-center justify-center text-gray-300 font-bold">
              {gameState.your_library_size}
            </div>
            <span className="text-[10px] text-gray-500">Lib</span>
          </div>
          {/* Your graveyard */}
          <div className="flex items-center gap-1" title="Graveyard">
            <div className="w-[32px] h-[45px] bg-[#1a1a1a] border border-[#444] rounded text-[9px] flex items-center justify-center text-gray-400">
              {gameState.your_graveyard.length}
            </div>
            <span className="text-[10px] text-gray-500">GY</span>
          </div>
          {/* Your life */}
          <div className="ml-2 bg-green-900/50 border border-green-700 px-3 py-1 rounded">
            <span className="text-green-400 font-bold text-lg">{gameState.your_life}</span>
          </div>
        </div>

        {/* Center: action buttons */}
        <div className="flex items-center gap-2">
          {isMyTurn && passAction && (
            <button
              onClick={() => sendAction(passAction.action)}
              className="px-5 py-1.5 bg-[#c9a227] text-black font-bold rounded hover:bg-[#d4ad2e] transition-colors"
            >
              Pass
            </button>
          )}
          {isMyTurn && (
            <button
              onClick={() => sendAction({ PassPriority: null })}
              className="px-4 py-1.5 bg-[#333] text-white rounded hover:bg-[#444] text-sm transition-colors"
            >
              F6
            </button>
          )}
          <button
            onClick={() => sendAction({ Concede: null })}
            className="px-4 py-1.5 bg-[#333] text-red-400 rounded hover:bg-[#444] text-sm transition-colors"
          >
            Concede
          </button>
        </div>

        {/* Right: mana pool */}
        <div className="flex items-center gap-2 text-sm text-gray-400">
          <span>Mana:</span>
          <ManaPoolDisplay pool={gameState.your_mana_pool} />
        </div>
      </div>

      {/* Error display */}
      {error && (
        <div className="absolute top-12 left-1/2 -translate-x-1/2 bg-red-900 text-white px-4 py-2 rounded shadow-lg">
          {error}
        </div>
      )}
    </div>
  )
}

function PermanentCard({ perm, isOwn, highlight, onClick }: {
  perm: PermanentView
  isOwn: boolean
  highlight?: boolean
  onClick?: () => void
}) {
  return (
    <div
      className={`relative w-[75px] h-[105px] rounded transition-all duration-300 animate-card-enter ${
        perm.tapped ? 'rotate-12 opacity-70' : ''
      } ${
        highlight ? 'ring-2 ring-[#c9a227] animate-pulse-gold' : ''
      } ${onClick ? 'cursor-pointer hover:ring-1 hover:ring-[#c9a227] hover:scale-105' : ''}`}
      onClick={onClick}
      title={`${perm.name}${perm.keywords.length > 0 ? '\n' + perm.keywords.join(', ') : ''}`}
    >
      <img
        src={scryfallSmallUrl(perm.name)}
        alt={perm.name}
        className="w-full h-full rounded object-cover"
        loading="lazy"
        onError={(e) => {
          (e.target as HTMLImageElement).style.display = 'none'
          const fallback = (e.target as HTMLImageElement).nextElementSibling
          if (fallback) fallback.classList.remove('hidden')
        }}
      />
      <div className={`hidden absolute inset-0 rounded border p-1 text-[7px] flex flex-col justify-between ${
        isOwn ? 'bg-[#1a2e1a] border-[#4a4]' : 'bg-[#1a1a2e] border-[#444]'
      }`}>
        <div className="font-bold text-white truncate">{perm.name}</div>
        {perm.power !== null && (
          <div className="text-white text-right font-bold">{perm.power}/{perm.toughness}</div>
        )}
      </div>
      {/* P/T overlay — only for creatures (non-zero P/T) */}
      {perm.power !== null && (perm.power !== 0 || perm.toughness !== 0) && (
        <div className="absolute bottom-0 right-0 bg-black/70 text-white text-[9px] font-bold px-1 rounded-tl rounded-br">
          {perm.power}/{perm.toughness}
          {perm.damage_marked > 0 && <span className="text-red-400"> -{perm.damage_marked}</span>}
        </div>
      )}
      {/* Tapped indicator */}
      {perm.tapped && (
        <div className="absolute top-0 left-0 bg-black/70 text-gray-400 text-[7px] px-0.5 rounded-br">T</div>
      )}
    </div>
  )
}

function ManaPoolDisplay({ pool }: { pool: ManaPoolView }) {
  const parts: [string, number, string][] = [
    ['W', pool.white, 'text-yellow-200'],
    ['U', pool.blue, 'text-blue-400'],
    ['B', pool.black, 'text-gray-400'],
    ['R', pool.red, 'text-red-400'],
    ['G', pool.green, 'text-green-400'],
    ['C', pool.colorless, 'text-gray-300'],
  ]
  const active = parts.filter(([, count]) => count > 0)
  if (active.length === 0) return <span className="text-gray-600">empty</span>
  return (
    <span className="flex gap-1">
      {active.map(([sym, count, color]) => (
        <span key={sym} className={color}>{count}{sym}</span>
      ))}
    </span>
  )
}
