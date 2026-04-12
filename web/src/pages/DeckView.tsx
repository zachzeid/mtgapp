import { useEffect, useState } from 'react'
import { Link, useNavigate } from 'react-router-dom'
import { searchCards } from '../api/cards'
import { useDeckStore } from '../stores/deckStore'
import CardImage from '../components/CardImage'
import CardModal from '../components/CardModal'
import type { CardSearchResult } from '../types/game'

const BASIC_LANDS = ['Forest', 'Island', 'Mountain', 'Plains', 'Swamp']
const CATEGORY_ORDER = ['Commander', 'Creatures', 'Instants', 'Sorceries', 'Enchantments', 'Artifacts', 'Planeswalkers', 'Lands', 'Other']

export default function DeckView() {
  const navigate = useNavigate()
  const { currentDeck, saveDeck, removeCard } = useDeckStore()
  const [cardTypeCache, setCardTypeCache] = useState<Record<string, string>>({})
  const [selectedIndex, setSelectedIndex] = useState<number | null>(null)
  const [saveMessage, setSaveMessage] = useState('')

  // Fetch card types for all unique cards in the deck
  const cardsKey = currentDeck.cards.join(',')
  useEffect(() => {
    const unique = [...new Set(currentDeck.cards)].filter(name => !BASIC_LANDS.includes(name))
    if (unique.length === 0) return

    const missing = unique.filter(name => !cardTypeCache[name])
    if (missing.length === 0) return

    Promise.all(
      missing.map(name =>
        searchCards({ name, limit: 1 }).then(res =>
          res.cards.length > 0 ? { name, type_line: res.cards[0].type_line } : null
        ).catch(() => null)
      )
    ).then(results => {
      const newCache: Record<string, string> = {}
      for (const r of results) {
        if (r) newCache[r.name] = r.type_line
      }
      if (Object.keys(newCache).length > 0) {
        setCardTypeCache(prev => ({ ...prev, ...newCache }))
      }
    })
  }, [cardsKey]) // eslint-disable-line react-hooks/exhaustive-deps

  // Group cards
  const grouped = currentDeck.cards.reduce<Record<string, number>>((acc, name) => {
    acc[name] = (acc[name] || 0) + 1
    return acc
  }, {})

  const getCategory = (name: string): string => {
    // Commander is always its own category at the top
    if (currentDeck.commander && name === currentDeck.commander) return 'Commander'
    if (BASIC_LANDS.includes(name)) return 'Lands'
    const tl = (cardTypeCache[name] || '').toLowerCase()
    if (tl.includes('land')) return 'Lands'
    if (tl.includes('creature')) return 'Creatures'
    if (tl.includes('instant')) return 'Instants'
    if (tl.includes('sorcery')) return 'Sorceries'
    if (tl.includes('enchantment')) return 'Enchantments'
    if (tl.includes('artifact')) return 'Artifacts'
    if (tl.includes('planeswalker')) return 'Planeswalkers'
    return 'Other'
  }

  const categorized: Record<string, [string, number][]> = {}
  for (const [name, count] of Object.entries(grouped)) {
    const cat = getCategory(name)
    if (!categorized[cat]) categorized[cat] = []
    categorized[cat].push([name, count])
  }

  // Flat list for modal navigation
  const allCards = Object.entries(grouped).map(([name]) => ({
    id: 0, name, mana_cost: '', cmc: 0,
    type_line: cardTypeCache[name] || '',
    oracle_text: '', power: null, toughness: null, loyalty: null, keywords: [],
  } as CardSearchResult))

  const handleSave = () => {
    saveDeck()
    setSaveMessage('Saved!')
    setTimeout(() => setSaveMessage(''), 2000)
  }

  if (currentDeck.cards.length === 0) {
    return (
      <div className="min-h-screen bg-[#0a0a15] text-white flex flex-col items-center justify-center gap-4">
        <div className="text-4xl">🃏</div>
        <div className="text-gray-400">This deck is empty</div>
        <button onClick={() => navigate('/decks/edit')}
          className="px-6 py-2 bg-[#c9a227] text-black font-bold rounded hover:bg-[#d4ad2e]">
          Add Cards
        </button>
      </div>
    )
  }

  return (
    <div className="min-h-screen bg-[#0a0a15] text-white">
      {/* Header */}
      <div className="flex items-center justify-between px-6 py-3 bg-[#1a1a2e] border-b border-[#333] sticky top-0 z-10">
        <div className="flex items-center gap-4">
          <Link to="/decks" className="text-gray-400 hover:text-white">← Decks</Link>
          <h1 className="text-xl font-bold">{currentDeck.name || 'Untitled Deck'}</h1>
          <span className="text-gray-400 text-sm">{currentDeck.cards.length} cards · {currentDeck.format}</span>
        </div>
        <div className="flex gap-2">
          <button onClick={() => navigate('/decks/edit')}
            className="px-4 py-1.5 bg-[#333] rounded text-sm hover:bg-[#444]">
            ✏️ Edit
          </button>
          <button onClick={handleSave}
            className="px-4 py-1.5 bg-[#c9a227] text-black font-bold rounded text-sm hover:bg-[#d4ad2e]">
            {saveMessage || '💾 Save'}
          </button>
        </div>
      </div>

      {/* Deck cards grouped by type */}
      <div className="p-6">
        {CATEGORY_ORDER.filter(cat => categorized[cat]?.length > 0).map(cat => {
          const cards = categorized[cat]!
          const catCount = cards.reduce((sum, [, c]) => sum + c, 0)
          return (
            <div key={cat} className="mb-8">
              <h2 className="text-[#c9a227] font-bold text-sm mb-3 uppercase tracking-wider">
                {cat} ({catCount})
              </h2>
              <div className="grid grid-cols-4 sm:grid-cols-5 md:grid-cols-6 lg:grid-cols-8 xl:grid-cols-10 gap-3">
                {cards.sort(([a], [b]) => a.localeCompare(b)).map(([name, count]) => {
                  const flatIndex = allCards.findIndex(c => c.name === name)
                  return (
                    <div key={name} className="relative group">
                      <CardImage card={{ name }} onClick={() => setSelectedIndex(flatIndex)} />
                      {count > 1 && (
                        <span className="absolute top-1 right-1 bg-[#c9a227] text-black text-[10px] font-bold px-1.5 py-0.5 rounded-full">
                          {count}x
                        </span>
                      )}
                      <button onClick={() => removeCard(name)}
                        className="absolute top-1 left-1 bg-red-600 text-white text-[10px] px-1 py-0.5 rounded opacity-0 group-hover:opacity-100 transition-opacity">
                        ✕
                      </button>
                      <div className="text-[9px] text-gray-400 truncate text-center mt-1">{name}</div>
                    </div>
                  )
                })}
              </div>
            </div>
          )
        })}
      </div>

      {/* Card modal */}
      {selectedIndex !== null && allCards[selectedIndex] && (
        <CardModal
          card={allCards[selectedIndex]}
          onClose={() => setSelectedIndex(null)}
          onPrev={() => setSelectedIndex(i => i !== null && i > 0 ? i - 1 : i)}
          onNext={() => setSelectedIndex(i => i !== null && i < allCards.length - 1 ? i + 1 : i)}
          onAddToDeck={() => {}}
          hasPrev={selectedIndex > 0}
          hasNext={selectedIndex < allCards.length - 1}
        />
      )}
    </div>
  )
}
