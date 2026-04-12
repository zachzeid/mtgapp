import { useState, useEffect } from 'react'
import { Link, useNavigate } from 'react-router-dom'
import { useDeckStore } from '../stores/deckStore'

export default function Play() {
  const [mode, setMode] = useState<'menu' | 'create' | 'join'>('menu')
  const [roomCode, setRoomCode] = useState('')
  const [joinCode, setJoinCode] = useState('')
  const [playerName, setPlayerName] = useState('Player')
  const [selectedDeck, setSelectedDeck] = useState(-1)
  const [vsAi, setVsAi] = useState(false)
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState('')
  const navigate = useNavigate()

  const { savedDecks, loadSavedDecks } = useDeckStore()

  useEffect(() => {
    loadSavedDecks()
  }, [loadSavedDecks])

  const createRoom = async () => {
    if (selectedDeck < 0) {
      setError('Select a deck first')
      return
    }
    setLoading(true)
    setError('')
    try {
      const res = await fetch('/api/rooms', { method: 'POST' })
      const data = await res.json()
      const code = data.code
      setRoomCode(code)

      if (vsAi) {
        // Pass the deck format so AI generates a matching deck
        const deckFormat = savedDecks[selectedDeck]?.format || 'standard'
        await fetch(`/api/rooms/${code}/ai`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            model: 'us.anthropic.claude-sonnet-4-20250514-v1:0',
            region: 'us-east-1',
            format: deckFormat,
            colors: 'R,G',
          }),
        })
      }

      // Store deck + player name for the game board to use
      sessionStorage.setItem('mtg-player-name', playerName)
      sessionStorage.setItem('mtg-deck', JSON.stringify(savedDecks[selectedDeck].cards))

      navigate(`/game/${code}`)
    } catch (e) {
      setError('Failed to create room')
    } finally {
      setLoading(false)
    }
  }

  const joinRoom = () => {
    if (selectedDeck < 0) {
      setError('Select a deck first')
      return
    }
    if (!joinCode.trim()) {
      setError('Enter a room code')
      return
    }
    sessionStorage.setItem('mtg-player-name', playerName)
    sessionStorage.setItem('mtg-deck', JSON.stringify(savedDecks[selectedDeck].cards))
    navigate(`/game/${joinCode.trim().toUpperCase()}`)
  }

  if (mode === 'menu') {
    return (
      <div className="min-h-screen bg-[#0a0a15] flex flex-col items-center justify-center gap-8">
        <Link to="/" className="absolute top-4 left-4 text-gray-400 hover:text-white">← Home</Link>
        <h1 className="text-3xl font-bold text-white">Play</h1>
        <div className="flex gap-6">
          <button
            onClick={() => setMode('create')}
            className="bg-[#1a1a2e] border border-[#c9a227] rounded-xl px-8 py-6 text-center hover:bg-[#1a1a3e] transition-colors"
          >
            <div className="text-3xl mb-2">Create Game</div>
            <div className="text-[#c9a227] font-bold">Host a new room</div>
          </button>
          <button
            onClick={() => setMode('join')}
            className="bg-[#1a1a2e] border border-[#333] rounded-xl px-8 py-6 text-center hover:border-[#c9a227] transition-colors"
          >
            <div className="text-3xl mb-2">Join Game</div>
            <div className="text-white font-bold">Enter a room code</div>
          </button>
        </div>
      </div>
    )
  }

  return (
    <div className="min-h-screen bg-[#0a0a15] flex flex-col items-center justify-center gap-6">
      <button onClick={() => setMode('menu')} className="absolute top-4 left-4 text-gray-400 hover:text-white">← Back</button>

      <h2 className="text-2xl font-bold text-white">
        {mode === 'create' ? 'Create Game' : 'Join Game'}
      </h2>

      <div className="bg-[#1a1a2e] rounded-xl p-6 w-[400px] flex flex-col gap-4">
        {/* Player name */}
        <div>
          <label className="text-gray-400 text-sm block mb-1">Your Name</label>
          <input
            value={playerName}
            onChange={(e) => setPlayerName(e.target.value)}
            className="w-full bg-[#0a0a15] border border-[#444] text-white px-3 py-2 rounded focus:border-[#c9a227] outline-none"
          />
        </div>

        {/* Deck selection */}
        <div>
          <label className="text-gray-400 text-sm block mb-1">Select Deck</label>
          {savedDecks.length === 0 ? (
            <div className="text-gray-500 text-sm">
              No saved decks. <Link to="/decks" className="text-[#c9a227] hover:underline">Build one first</Link>.
            </div>
          ) : (
            <select
              value={selectedDeck}
              onChange={(e) => setSelectedDeck(Number(e.target.value))}
              className="w-full bg-[#0a0a15] border border-[#444] text-white px-3 py-2 rounded"
            >
              <option value={-1} disabled>Choose a deck...</option>
              {savedDecks.map((d, i) => (
                <option key={i} value={i}>{d.name} ({d.cards.length} cards)</option>
              ))}
            </select>
          )}
        </div>

        {/* Mode-specific */}
        {mode === 'create' && (
          <div className="flex items-center gap-2">
            <input
              type="checkbox"
              id="vsAi"
              checked={vsAi}
              onChange={(e) => setVsAi(e.target.checked)}
              className="accent-[#c9a227]"
            />
            <label htmlFor="vsAi" className="text-gray-300 text-sm">Play vs AI</label>
          </div>
        )}

        {mode === 'join' && (
          <div>
            <label className="text-gray-400 text-sm block mb-1">Room Code</label>
            <input
              value={joinCode}
              onChange={(e) => setJoinCode(e.target.value.toUpperCase())}
              placeholder="ABC123"
              maxLength={6}
              className="w-full bg-[#0a0a15] border border-[#444] text-white px-3 py-2 rounded text-center text-2xl tracking-widest font-mono focus:border-[#c9a227] outline-none"
            />
          </div>
        )}

        {error && <div className="text-red-400 text-sm">{error}</div>}

        <button
          onClick={mode === 'create' ? createRoom : joinRoom}
          disabled={loading || selectedDeck < 0}
          className="w-full py-3 bg-[#c9a227] text-black font-bold rounded hover:bg-[#d4ad2e] transition-colors disabled:opacity-50"
        >
          {loading ? 'Creating...' : mode === 'create' ? 'Create Room' : 'Join Room'}
        </button>
      </div>

      {roomCode && (
        <div className="text-center">
          <div className="text-gray-400 text-sm">Room Code:</div>
          <div className="text-4xl font-mono font-bold text-[#c9a227] tracking-widest">{roomCode}</div>
          <div className="text-gray-500 text-sm mt-1">Share this code with your opponent</div>
        </div>
      )}
    </div>
  )
}
