import { useEffect, useState } from 'react'
import { Link, useNavigate } from 'react-router-dom'
import { useDeckStore } from '../stores/deckStore'

const FORMATS = [
  { value: 'standard', label: 'Standard (60)' },
  { value: 'modern', label: 'Modern (60)' },
  { value: 'commander', label: 'Commander (100)' },
  { value: 'legacy', label: 'Legacy (60)' },
  { value: 'pioneer', label: 'Pioneer (60)' },
  { value: 'pauper', label: 'Pauper (60)' },
]

const COLOR_OPTIONS = [
  { value: 'W', label: 'White', emoji: '☀️' },
  { value: 'U', label: 'Blue', emoji: '💧' },
  { value: 'B', label: 'Black', emoji: '💀' },
  { value: 'R', label: 'Red', emoji: '🔥' },
  { value: 'G', label: 'Green', emoji: '🌲' },
]

export default function DeckManager() {
  const navigate = useNavigate()
  const { savedDecks, loadSavedDecks, loadDeck, deleteDeck, renameDeck, newDeck, setDeck } = useDeckStore()
  const [showGenerate, setShowGenerate] = useState(false)
  const [genFormat, setGenFormat] = useState('standard')
  const [genColors, setGenColors] = useState<string[]>(['R', 'G'])
  const [generating, setGenerating] = useState(false)
  const [renamingIndex, setRenamingIndex] = useState<number | null>(null)
  const [renameValue, setRenameValue] = useState('')

  useEffect(() => { loadSavedDecks() }, [loadSavedDecks])

  const handleNew = () => {
    newDeck()
    navigate('/decks/edit')
  }

  const handleLoad = (index: number) => {
    loadDeck(index)
    navigate('/decks/view')
  }

  const handleEdit = (index: number) => {
    loadDeck(index)
    navigate('/decks/edit')
  }

  const handleGenerate = async () => {
    setGenerating(true)
    try {
      const res = await fetch(`/api/decks/generate?format=${genFormat}&colors=${genColors.join(',')}`)
      const data = await res.json()
      setDeck(data.name, data.cards, data.format, data.commander || undefined)
      navigate('/decks/view')
    } catch (e) {
      console.error('Generation failed:', e)
    } finally {
      setGenerating(false)
    }
  }

  const toggleColor = (c: string) => {
    setGenColors(prev => prev.includes(c) ? prev.filter(x => x !== c) : [...prev, c])
  }

  return (
    <div className="min-h-screen bg-[#0a0a15] text-white">
      <div className="flex items-center justify-between px-6 py-4 bg-[#1a1a2e] border-b border-[#333]">
        <div className="flex items-center gap-4">
          <Link to="/" className="text-gray-400 hover:text-white">← Home</Link>
          <h1 className="text-xl font-bold">My Decks</h1>
        </div>
        <div className="flex gap-2">
          <button onClick={() => setShowGenerate(!showGenerate)} className="px-4 py-2 bg-[#333] rounded hover:bg-[#444] text-sm">
            ⚡ Generate
          </button>
          <button onClick={handleNew} className="px-4 py-2 bg-[#c9a227] text-black font-bold rounded hover:bg-[#d4ad2e] text-sm">
            + New Deck
          </button>
        </div>
      </div>

      {/* Generate panel */}
      {showGenerate && (
        <div className="mx-6 mt-4 p-4 bg-[#1a1a2e] rounded-lg border border-[#333]">
          <div className="flex items-end gap-4">
            <div>
              <label className="text-xs text-gray-400 block mb-1">Format</label>
              <select value={genFormat} onChange={e => setGenFormat(e.target.value)}
                className="bg-[#0a0a15] border border-[#444] text-white px-3 py-2 rounded text-sm">
                {FORMATS.map(f => <option key={f.value} value={f.value}>{f.label}</option>)}
              </select>
            </div>
            <div>
              <label className="text-xs text-gray-400 block mb-1">Colors</label>
              <div className="flex gap-1">
                {COLOR_OPTIONS.map(c => (
                  <button key={c.value} onClick={() => toggleColor(c.value)}
                    className={`px-3 py-2 rounded text-sm ${genColors.includes(c.value) ? 'bg-[#c9a227] text-black font-bold' : 'bg-[#0a0a15] border border-[#444] text-gray-400'}`}>
                    {c.emoji}
                  </button>
                ))}
              </div>
            </div>
            <button onClick={handleGenerate} disabled={generating || genColors.length === 0}
              className="px-6 py-2 bg-[#c9a227] text-black font-bold rounded hover:bg-[#d4ad2e] disabled:opacity-50 text-sm">
              {generating ? 'Generating...' : 'Generate Deck'}
            </button>
          </div>
        </div>
      )}

      {/* Deck grid */}
      <div className="p-6">
        {savedDecks.length === 0 ? (
          <div className="text-center py-20">
            <div className="text-4xl mb-4">🃏</div>
            <div className="text-gray-400 text-lg mb-4">No decks yet</div>
            <button onClick={handleNew} className="px-6 py-3 bg-[#c9a227] text-black font-bold rounded-lg hover:bg-[#d4ad2e]">
              Create Your First Deck
            </button>
          </div>
        ) : (
          <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4 gap-4">
            {savedDecks.map((deck, i) => (
              <div key={i} className="bg-[#1a1a2e] border border-[#333] rounded-lg overflow-hidden hover:border-[#c9a227] transition-colors group">
                <div className="p-4 cursor-pointer" onClick={() => handleLoad(i)}>
                  {renamingIndex === i ? (
                    <input autoFocus value={renameValue}
                      onChange={e => setRenameValue(e.target.value)}
                      onBlur={() => { if (renameValue.trim()) renameDeck(i, renameValue.trim()); setRenamingIndex(null) }}
                      onKeyDown={e => { if (e.key === 'Enter') { if (renameValue.trim()) renameDeck(i, renameValue.trim()); setRenamingIndex(null) } if (e.key === 'Escape') setRenamingIndex(null) }}
                      onClick={e => e.stopPropagation()}
                      className="bg-[#0a0a15] border border-[#c9a227] text-white px-2 py-1 rounded w-full outline-none text-sm"
                    />
                  ) : (
                    <h3 className="font-bold text-white truncate">{deck.name || 'Untitled Deck'}</h3>
                  )}
                  <div className="text-gray-400 text-sm mt-1">{deck.cards.length} cards · {deck.format}</div>
                </div>
                <div className="flex border-t border-[#333] opacity-0 group-hover:opacity-100 transition-opacity">
                  <button onClick={() => handleEdit(i)} className="flex-1 py-2 text-xs text-gray-400 hover:text-white hover:bg-[#0a0a15]">Edit</button>
                  <button onClick={() => { setRenamingIndex(i); setRenameValue(deck.name) }} className="flex-1 py-2 text-xs text-gray-400 hover:text-[#c9a227] hover:bg-[#0a0a15] border-l border-[#333]">Rename</button>
                  <button onClick={() => { if (confirm(`Delete "${deck.name || 'Untitled'}"?`)) deleteDeck(i) }} className="flex-1 py-2 text-xs text-gray-400 hover:text-red-400 hover:bg-[#0a0a15] border-l border-[#333]">Delete</button>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  )
}
