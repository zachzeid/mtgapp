import { useEffect, useRef, useCallback, useState } from 'react'
import { Link, useParams } from 'react-router-dom'
import { GameConnection } from '../api/websocket'
import { useGameStore } from '../stores/gameStore'
import type { PermanentView, ManaPoolView, CardView } from '../types/game'

function scryfallSmallUrl(name: string): string {
  let cleanName = name
  if (cleanName.startsWith('A-')) cleanName = cleanName.slice(2)
  if (cleanName.includes(' // ')) cleanName = cleanName.split(' // ')[0]
  return `https://api.scryfall.com/cards/named?fuzzy=${encodeURIComponent(cleanName)}&format=image&version=small`
}

// Phase color coding
function phaseColor(phase: string, step: string): string {
  if (step === 'Upkeep' || step === 'Draw' || phase === 'Ending') return 'text-gray-400'
  if (phase === 'PrecombatMain' || phase === 'PostcombatMain') return 'text-green-400'
  if (phase === 'Combat') return 'text-red-400'
  return 'text-gray-400'
}

function phaseBgColor(phase: string, step: string): string {
  if (step === 'Upkeep' || step === 'Draw' || phase === 'Ending') return 'bg-[#15152a]'
  if (phase === 'PrecombatMain' || phase === 'PostcombatMain') return 'bg-[#152a15]'
  if (phase === 'Combat') return 'bg-[#2a1515]'
  return 'bg-[#15152a]'
}

function phaseLabel(phase: string, step: string): string {
  if (phase === 'PrecombatMain') return 'Main Phase 1'
  if (phase === 'PostcombatMain') return 'Main Phase 2'
  if (phase === 'Combat') {
    if (step === 'DeclareAttackers') return 'Combat — Declare Attackers'
    if (step === 'DeclareBlockers') return 'Combat — Declare Blockers'
    if (step === 'CombatDamage') return 'Combat — Damage'
    return `Combat — ${step}`
  }
  if (phase === 'Beginning') return step === 'Upkeep' ? 'Upkeep' : step === 'Draw' ? 'Draw' : step
  if (phase === 'Ending') return step === 'Cleanup' ? 'Cleanup' : 'End Step'
  return `${phase} — ${step}`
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
    addLogEntry,
    gameLog,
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

  const sendAction = useCallback((action: any) => {
    connRef.current?.sendAction(action)
  }, [])

  const [showLog, setShowLog] = useState(false)
  const [targetingSpell, setTargetingSpell] = useState<{ cardName: string; objectId: number; options: typeof castActions } | null>(null)
  const [hoveredCard, setHoveredCard] = useState<{ name: string; x: number; y: number } | null>(null)
  const logEndRef = useRef<HTMLDivElement>(null)
  const isMyTurn = gameState?.priority_holder === 'you'

  // Clear targeting mode when state changes
  useEffect(() => {
    setTargetingSpell(null)
  }, [gameState?.step, gameState?.turn_number])

  // Smart auto-pass: only when there's truly nothing to do
  // Do NOT auto-pass when:
  // - Stack has items (you might want to respond)
  // - It's a combat step with attack/block options
  // - You have castable instants (response opportunity)
  useEffect(() => {
    if (!gameState || !isMyTurn) return
    const actions = gameState.legal_actions

    // Only auto-pass if the ONLY action is pass_priority
    if (actions.length !== 1 || actions[0].tool_name !== 'pass_priority') return

    // Don't auto-pass if there's stuff on the stack — that's your response window
    if (gameState.stack.length > 0) return

    // Don't auto-pass during combat declare steps
    if (gameState.step === 'DeclareAttackers' || gameState.step === 'DeclareBlockers') return

    const timer = setTimeout(() => {
      sendAction(actions[0].action)
    }, 500) // slightly slower for readability
    return () => clearTimeout(timer)
  }, [gameState?.step, gameState?.turn_number, isMyTurn, gameState?.legal_actions, sendAction])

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
        <Link to="/play" className="text-gray-400 hover:text-white mt-8">&larr; Leave</Link>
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

  const myPerms = gameState.battlefield.filter(p => p.controller === 'you')
  const oppPerms = gameState.battlefield.filter(p => p.controller !== 'you')

  // Find legal actions by category
  const passAction = gameState.legal_actions.find(a => a.tool_name.startsWith('pass_priority'))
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

  // Auto-passing detection for visual indicator
  const isAutoPassing = isMyTurn
    && gameState.legal_actions.length === 1
    && gameState.legal_actions[0].tool_name === 'pass_priority'

  const handleCardClick = (card: CardView) => {
    // Cancel targeting if clicking a different card
    setTargetingSpell(null)

    const canPlay = landActions.find(a => a.action?.PlayLand === card.object_id)
    if (canPlay) {
      addLogEntry(`You played ${card.name}`, 'action')
      sendAction(canPlay.action)
      return
    }

    // Find all cast options for this card (may have multiple targets)
    const cardCastOptions = castActions.filter(a => a.action?.CastSpell?.[0] === card.object_id)

    if (cardCastOptions.length === 1) {
      // Only one option (no target or single target) — cast immediately
      addLogEntry(`You cast ${card.name}`, 'action')
      sendAction(cardCastOptions[0].action)
      return
    }

    if (cardCastOptions.length > 1) {
      // Multiple targets available — enter targeting mode
      setTargetingSpell({
        cardName: card.name,
        objectId: card.object_id,
        options: cardCastOptions,
      })
      addLogEntry(`Choose a target for ${card.name}...`, 'system')
      return
    }
  }

  const handlePermanentClick = (perm: PermanentView) => {
    const canTap = tapActions.find(a => a.action?.ActivateAbility?.[0] === perm.object_id)
    if (canTap) {
      addLogEntry(`You tapped ${perm.name}`, 'action')
      sendAction(canTap.action)
      return
    }
  }

  return (
    <div className="h-screen bg-[#0a0a15] text-white flex flex-col overflow-hidden select-none">
      {/* ===== OPPONENT INFO BAR ===== */}
      <div className="flex items-center justify-between px-4 py-2 bg-[#1a1a2e] border-b border-[#333] shrink-0">
        <div className="flex items-center gap-3">
          <div className="bg-red-800/80 text-white px-3 py-0.5 rounded-lg font-bold text-lg min-w-[40px] text-center">
            {gameState.opponent.life}
          </div>
          <span className="font-bold text-sm">{gameState.opponent.name}</span>
          {/* Opponent hand count */}
          <div className="flex items-center gap-1 ml-2">
            <div className="flex -space-x-2">
              {Array.from({ length: Math.min(gameState.opponent.hand_size, 7) }).map((_, i) => (
                <div key={i} className="w-[14px] h-[20px] bg-[#2a1a3e] border border-[#555] rounded-sm" />
              ))}
            </div>
            <span className="text-[10px] text-gray-400 ml-1">{gameState.opponent.hand_size}</span>
          </div>
        </div>
        <div className="flex items-center gap-3">
          {/* Opponent graveyard */}
          <GraveyardVisual cards={gameState.opponent.graveyard} small />
          {/* Opponent library */}
          <LibraryVisual count={gameState.opponent.library_size} small />
        </div>
      </div>

      {/* ===== OPPONENT BATTLEFIELD ===== */}
      <div className="flex-1 flex items-center justify-center gap-2 p-3 overflow-x-auto min-h-0">
        {oppPerms.length === 0 ? (
          <div className="text-gray-700 text-sm italic">No permanents</div>
        ) : (
          oppPerms.map(p => (
            <PermanentCard key={p.object_id} perm={p} isOwn={false}
              onHover={(name, x, y) => name ? setHoveredCard({ name, x, y }) : setHoveredCard(null)} />
          ))
        )}
      </div>

      {/* ===== TURN / PHASE INDICATOR ===== */}
      <div className={`px-4 py-2 ${phaseBgColor(gameState.phase, gameState.step)} border-y ${isMyTurn && !isAutoPassing ? 'border-[#c9a227]' : 'border-[#333]'} text-center shrink-0 transition-colors duration-300`}>
        <div className="flex items-center justify-center gap-3">
          <span className="text-gray-500 text-xs">Turn {gameState.turn_number}</span>
          <span className={`font-bold text-sm ${phaseColor(gameState.phase, gameState.step)}`}>
            {phaseLabel(gameState.phase, gameState.step)}
          </span>
          {isMyTurn && !isAutoPassing && (
            <span className="bg-[#c9a227] text-black text-xs font-bold px-2 py-0.5 rounded animate-pulse">
              YOUR TURN
            </span>
          )}
          {!isMyTurn && !isAutoPassing && gameState.priority_holder && (
            <span className="text-gray-500 text-xs">
              {gameState.priority_holder}&apos;s turn
            </span>
          )}
          {isAutoPassing && (
            <span className="text-gray-500 text-xs italic">auto-passing...</span>
          )}
        </div>
        {/* Stack display */}
        {gameState.stack.length > 0 && (
          <div className="mt-1 text-xs text-orange-300 animate-fade-in">
            Stack: {gameState.stack.map(s => s.description).join(' → ')}
          </div>
        )}
        {/* Combat info */}
        {gameState.combat && gameState.combat.attackers.length > 0 && (
          <div className="mt-1 text-xs text-red-300">
            Attacking: {gameState.combat.attackers.map(a => `${a.name}${a.blockers.length > 0 ? ` (blocked by ${a.blockers.join(', ')})` : ''}`).join(', ')}
          </div>
        )}
      </div>

      {/* ===== COMBAT ACTIONS ===== */}
      {isAttackStep && isMyTurn && (
        <div className="px-4 py-2 bg-[#2a1515] border-b border-red-900/50 flex gap-2 items-center justify-center flex-wrap shrink-0 animate-fade-in">
          <span className="text-red-400 text-xs font-bold mr-1">Attackers:</span>
          {attackActions.map(a => (
            <button
              key={a.tool_name}
              onClick={() => sendAction(a.action)}
              className="px-3 py-1 bg-red-800 text-white text-xs rounded hover:bg-red-700 transition-colors"
            >
              {a.description}
            </button>
          ))}
        </div>
      )}

      {isBlockStep && isMyTurn && (
        <div className="px-4 py-2 bg-[#15152a] border-b border-blue-900/50 flex gap-2 items-center justify-center flex-wrap shrink-0 animate-fade-in">
          <span className="text-blue-400 text-xs font-bold mr-1">Blockers:</span>
          {blockActions.map(a => (
            <button
              key={a.tool_name}
              onClick={() => sendAction(a.action)}
              className="px-3 py-1 bg-blue-800 text-white text-xs rounded hover:bg-blue-700 transition-colors"
            >
              {a.description}
            </button>
          ))}
        </div>
      )}

      {/* ===== YOUR BATTLEFIELD ===== */}
      <div className="flex-1 flex items-center justify-center gap-2 p-3 overflow-x-auto min-h-0">
        {myPerms.length === 0 ? (
          <div className="text-gray-700 text-sm italic">No permanents</div>
        ) : (
          myPerms.map(p => {
            const canTap = tapActions.some(a => a.action?.ActivateAbility?.[0] === p.object_id)
            return (
              <PermanentCard
                key={p.object_id}
                perm={p}
                isOwn={true}
                highlight={canTap}
                onClick={() => handlePermanentClick(p)}
                onHover={(name, x, y) => name ? setHoveredCard({ name, x, y }) : setHoveredCard(null)}
              />
            )
          })
        )}
      </div>

      {/* ===== YOUR HAND + ZONES BAR ===== */}
      <div className="px-3 py-2 bg-[#1a1a2e] border-t border-[#333] shrink-0">
        <div className="flex items-end gap-3">
          {/* Left: Library + Graveyard */}
          <div className="flex items-end gap-2 shrink-0">
            <LibraryVisual count={gameState.your_library_size} />
            <GraveyardVisual cards={gameState.your_graveyard} />
          </div>

          {/* Center: Your hand */}
          <div className="flex-1 flex flex-col items-center min-w-0">
            <div className="text-[10px] text-gray-500 mb-0.5">
              Hand ({gameState.your_hand.length})
            </div>
            <div className="flex gap-1.5 justify-center overflow-x-auto pb-1 max-w-full">
            {gameState.your_hand.map(card => {
              const canPlay = landActions.some(a => a.action?.PlayLand === card.object_id)
              const canCast = castActions.some(a => a.action?.CastSpell?.[0] === card.object_id)
              const isPlayable = canPlay || canCast

              return (
                <div
                  key={card.object_id}
                  className={`relative w-[72px] h-[100px] rounded cursor-pointer transition-all duration-200 hover:-translate-y-3 hover:scale-110 hover:z-10 animate-card-enter shrink-0 ${
                    isPlayable ? 'ring-2 ring-[#c9a227] animate-pulse-gold' : ''
                  } group`}
                  onClick={() => handleCardClick(card)}
                  onMouseEnter={(e) => {
                    const rect = e.currentTarget.getBoundingClientRect()
                    setHoveredCard({ name: card.name, x: rect.left + rect.width / 2, y: rect.top - 10 })
                  }}
                  onMouseLeave={() => setHoveredCard(null)}
                >
                  <img
                    src={scryfallSmallUrl(card.name)}
                    alt={card.name}
                    className="w-full h-full rounded object-cover"
                    loading="lazy"
                    onError={(e) => {
                      (e.target as HTMLImageElement).style.display = 'none'
                      const fallback = (e.target as HTMLImageElement).nextElementSibling
                      if (fallback) fallback.classList.remove('hidden')
                    }}
                  />
                  <div className="hidden absolute inset-0 p-1 flex flex-col justify-between text-[7px] bg-[#1a1a2e] rounded border border-[#444]">
                    <div className="font-bold text-white truncate">{card.name}</div>
                    <div className="text-gray-400 truncate">{card.mana_cost}</div>
                    {card.power !== null && (
                      <div className="text-white text-right">{card.power}/{card.toughness}</div>
                    )}
                  </div>
                </div>
              )
            })}
            </div>
          </div>

          {/* Right: Action buttons + mana */}
          <div className="flex flex-col items-end gap-1.5 shrink-0">
            {/* Mana pool */}
            <ManaPoolDisplay pool={gameState.your_mana_pool} />
            {/* Life total */}
            <div className="bg-green-900/50 border border-green-700/60 px-2.5 py-0.5 rounded-lg">
              <span className="text-green-400 font-bold text-base">{gameState.your_life}</span>
            </div>
            {/* Action buttons */}
            <div className="flex items-center gap-1.5">
              {isMyTurn && passAction && !isAutoPassing && (
                <button
                  onClick={() => sendAction(passAction.action)}
                  className="px-4 py-1 bg-[#c9a227] text-black font-bold text-sm rounded hover:bg-[#d4ad2e] transition-colors"
                >
                  Pass
                </button>
              )}
              {isMyTurn && !isAutoPassing && (
                <button
                  onClick={() => sendAction({ PassPriority: null })}
                  className="px-3 py-1 bg-[#333] text-gray-300 text-xs rounded hover:bg-[#444] transition-colors"
                  title="Pass through all remaining phases"
                >
                  F6
                </button>
              )}
              <button
                onClick={() => sendAction({ Concede: null })}
                className="px-3 py-1 bg-[#222] text-red-400/70 text-xs rounded hover:bg-[#333] hover:text-red-400 transition-colors"
              >
                Concede
              </button>
            </div>
          </div>
        </div>
      </div>

      {/* ===== ERROR OVERLAY ===== */}
      {/* Targeting overlay */}
      {targetingSpell && (
        <div className="absolute inset-0 bg-black/40 z-30 flex items-center justify-center animate-fade-in"
             onClick={() => setTargetingSpell(null)}>
          <div className="bg-[#1a1a2e] border border-[#c9a227] rounded-lg p-4 max-w-[400px] shadow-2xl"
               onClick={e => e.stopPropagation()}>
            <h3 className="text-white font-bold mb-1">Choose target for {targetingSpell.cardName}</h3>
            <p className="text-gray-400 text-xs mb-3">Click a target or press Escape to cancel</p>
            <div className="flex flex-col gap-1 max-h-[300px] overflow-y-auto">
              {targetingSpell.options.map((opt, i) => (
                <button
                  key={i}
                  onClick={() => {
                    addLogEntry(`You cast ${targetingSpell.cardName} → ${opt.description}`, 'action')
                    sendAction(opt.action)
                    setTargetingSpell(null)
                  }}
                  className="text-left px-3 py-2 bg-[#0a0a15] border border-[#333] rounded hover:border-[#c9a227] hover:bg-[#15152a] transition-colors text-sm text-gray-200"
                >
                  {opt.description}
                </button>
              ))}
            </div>
            <button
              onClick={() => setTargetingSpell(null)}
              className="mt-3 w-full py-1 text-gray-500 text-xs hover:text-white"
            >
              Cancel
            </button>
          </div>
        </div>
      )}

      {/* Card hover preview */}
      {hoveredCard && (
        <div
          className="fixed z-50 pointer-events-none animate-fade-in"
          style={{
            left: Math.min(hoveredCard.x - 125, window.innerWidth - 260),
            top: Math.max(hoveredCard.y - 360, 10),
          }}
        >
          <img
            src={`https://api.scryfall.com/cards/named?fuzzy=${encodeURIComponent(hoveredCard.name)}&format=image&version=normal`}
            alt={hoveredCard.name}
            className="w-[250px] rounded-lg shadow-2xl border-2 border-[#c9a227]"
            onError={(e) => { (e.target as HTMLImageElement).style.display = 'none' }}
          />
        </div>
      )}

      {/* Stack response indicator */}
      {isMyTurn && gameState.stack.length > 0 && (
        <div className="absolute top-14 left-1/2 -translate-x-1/2 bg-orange-900/90 text-orange-200 px-4 py-2 rounded-lg shadow-lg text-sm animate-fade-in z-40 flex items-center gap-3">
          <span>⚡ Respond to: {gameState.stack[gameState.stack.length - 1]?.description}</span>
          <button
            onClick={() => {
              const pass = gameState.legal_actions.find(a => a.tool_name === 'pass_priority')
              if (pass) sendAction(pass.action)
            }}
            className="px-3 py-1 bg-orange-700 rounded text-xs hover:bg-orange-600"
          >
            Allow (Pass)
          </button>
        </div>
      )}

      {/* Error display */}
      {error && (
        <div className="absolute top-14 left-1/2 -translate-x-1/2 bg-red-900/90 text-white px-4 py-2 rounded-lg shadow-lg text-sm animate-fade-in z-50">
          {error}
        </div>
      )}

      {/* Game Log Toggle */}
      <button
        onClick={() => setShowLog(!showLog)}
        className="absolute top-14 right-2 bg-[#1a1a2e] border border-[#444] text-gray-400 hover:text-white px-2 py-1 rounded text-xs z-40"
      >
        {showLog ? 'Hide Log' : 'Log'}
        {gameLog.length > 0 && (
          <span className="ml-1 bg-[#c9a227] text-black px-1 rounded-full text-[9px]">{gameLog.length}</span>
        )}
      </button>

      {/* Game Log Panel */}
      {showLog && (
        <div className="absolute top-24 right-2 w-[300px] max-h-[400px] bg-[#1a1a2e]/95 border border-[#444] rounded-lg shadow-xl z-40 flex flex-col animate-fade-in">
          <div className="px-3 py-2 border-b border-[#333] flex justify-between items-center">
            <span className="text-xs font-bold text-gray-300">Game Log</span>
            <button onClick={() => setShowLog(false)} className="text-gray-500 hover:text-white text-xs">✕</button>
          </div>
          <div className="flex-1 overflow-y-auto p-2 text-[11px] leading-relaxed">
            {gameLog.map((entry, i) => (
              <div
                key={i}
                className={`py-0.5 ${
                  entry.type === 'action' ? 'text-[#c9a227]' :
                  entry.type === 'opponent' ? 'text-blue-300' :
                  entry.type === 'error' ? 'text-red-400' :
                  'text-gray-400'
                }`}
              >
                {entry.message}
              </div>
            ))}
            <div ref={logEndRef} />
          </div>
        </div>
      )}
    </div>
  )
}

// ===== Sub-components =====

function LibraryVisual({ count, small }: { count: number; small?: boolean }) {
  const w = small ? 'w-[36px]' : 'w-[55px]'
  const h = small ? 'h-[50px]' : 'h-[77px]'
  return (
    <div className={`relative ${w} ${h}`} title={`Library: ${count} cards`}>
      {/* Stacked card backs */}
      <div className="absolute inset-0 bg-[#2a1a3e] border border-[#555] rounded translate-x-0.5 translate-y-0.5" />
      <div className="absolute inset-0 bg-[#2a1a3e] border border-[#555] rounded translate-x-[1px] translate-y-[1px]" />
      <div className="relative w-full h-full bg-gradient-to-br from-[#3a2a5e] to-[#1a0a2e] border border-[#666] rounded flex items-center justify-center">
        <span className="text-white font-bold text-sm">{count}</span>
      </div>
    </div>
  )
}

function GraveyardVisual({ cards, small }: { cards: CardView[]; small?: boolean }) {
  const w = small ? 'w-[36px]' : 'w-[55px]'
  const h = small ? 'h-[50px]' : 'h-[77px]'
  return (
    <div className={`relative ${w} ${h}`} title={`Graveyard: ${cards.length} cards`}>
      {cards.length > 0 ? (
        <>
          <img
            src={scryfallSmallUrl(cards[cards.length - 1].name)}
            alt={cards[cards.length - 1].name}
            className="w-full h-full rounded object-cover opacity-60"
            loading="lazy"
          />
          <div className="absolute bottom-0 right-0 bg-black/80 text-white text-[9px] font-bold px-1 rounded-tl">
            {cards.length}
          </div>
        </>
      ) : (
        <div className="w-full h-full bg-[#1a1a1a] border border-[#333] rounded flex items-center justify-center text-gray-600 text-[8px]">
          GY
        </div>
      )}
    </div>
  )
}

function PermanentCard({ perm, isOwn, highlight, onClick, onHover }: {
  perm: PermanentView
  isOwn: boolean
  highlight?: boolean
  onClick?: () => void
  onHover?: (name: string | null, x: number, y: number) => void
}) {
  return (
    <div
      className={`relative w-[75px] h-[105px] rounded transition-all duration-300 animate-card-enter ${
        perm.tapped ? 'rotate-12 opacity-70' : ''
      } ${
        highlight ? 'ring-2 ring-[#c9a227] animate-pulse-gold' : ''
      } ${onClick ? 'cursor-pointer hover:ring-1 hover:ring-[#c9a227] hover:scale-105' : ''}`}
      onClick={onClick}
      onMouseEnter={(e) => {
        if (onHover) {
          const rect = e.currentTarget.getBoundingClientRect()
          onHover(perm.name, rect.left + rect.width / 2, rect.top - 10)
        }
      }}
      onMouseLeave={() => onHover?.(null, 0, 0)}
      title={`${perm.name}${perm.keywords.length > 0 ? '\n' + perm.keywords.join(', ') : ''}${perm.summoning_sick ? '\nSummoning sick' : ''}`}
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
      {/* P/T overlay */}
      {perm.power !== null && (perm.power !== 0 || perm.toughness !== 0) && (
        <div className="absolute bottom-0 right-0 bg-black/80 text-white text-[9px] font-bold px-1 rounded-tl rounded-br">
          {perm.power}/{perm.toughness}
          {perm.damage_marked > 0 && <span className="text-red-400"> -{perm.damage_marked}</span>}
        </div>
      )}
      {/* Tapped indicator */}
      {perm.tapped && (
        <div className="absolute top-0 left-0 bg-black/70 text-gray-400 text-[7px] px-0.5 rounded-br">T</div>
      )}
      {/* Summoning sick indicator — only for creatures (non-zero P/T) */}
      {perm.summoning_sick && !perm.tapped && isOwn && perm.power !== null && (perm.power !== 0 || perm.toughness !== 0) && (
        <div className="absolute top-0 right-0 bg-yellow-900/80 text-yellow-400 text-[6px] px-0.5 rounded-bl">S</div>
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
  if (active.length === 0) return <span className="text-gray-600 text-xs">No mana</span>
  return (
    <span className="flex gap-1 text-sm font-bold">
      {active.map(([sym, count, color]) => (
        <span key={sym} className={color}>{count}{sym}</span>
      ))}
    </span>
  )
}
