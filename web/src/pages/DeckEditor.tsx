import { useEffect, useState, useCallback, useRef } from 'react'
import { Link, useNavigate } from 'react-router-dom'
import { searchCards, fetchSets } from '../api/cards'
import { useDeckStore } from '../stores/deckStore'
import CardImage from '../components/CardImage'
import CardModal from '../components/CardModal'
import type { CardSearchResult } from '../types/game'

export default function DeckEditor() {
  const navigate = useNavigate()
  const [query, setQuery] = useState('')
  const [typeFilter, setTypeFilter] = useState('')
  const [colorFilter, setColorFilter] = useState('')
  const [setFilter, setSetFilter] = useState<string[]>([])
  const [setDropdownOpen, setSetDropdownOpen] = useState(false)
  const [setSearch, setSetSearch] = useState('')
  const [results, setResults] = useState<CardSearchResult[]>([])
  const [total, setTotal] = useState(0)
  const [page, setPage] = useState(1)
  const [loading, setLoading] = useState(false)
  const [hasMore, setHasMore] = useState(true)
  const [selectedCardIndex, setSelectedCardIndex] = useState<number | null>(null)
  const [sets, setSets] = useState<{ code: string; name: string }[]>([])
  const sentinelRef = useRef<HTMLDivElement>(null)
  const observerRef = useRef<IntersectionObserver | null>(null)

  const { currentDeck, addCard, saveDeck } = useDeckStore()

  const basicLands = ['Forest', 'Island', 'Mountain', 'Plains', 'Swamp']
  const isCommander = currentDeck.format === 'commander'
  const maxDeckSize = isCommander ? 100 : 60
  const maxCopies = isCommander ? 1 : 4

  // Group for copy checking
  const grouped = currentDeck.cards.reduce<Record<string, number>>((acc, name) => {
    acc[name] = (acc[name] || 0) + 1
    return acc
  }, {})

  const addCardChecked = (name: string) => {
    if (currentDeck.cards.length >= maxDeckSize) return
    const current = grouped[name] || 0
    if (!basicLands.includes(name) && current >= maxCopies) return
    addCard(name)
  }

  useEffect(() => { fetchSets().then(setSets).catch(() => {}) }, [])

  useEffect(() => {
    if (!setDropdownOpen) return
    const handler = (e: MouseEvent) => {
      if (!(e.target as HTMLElement).closest('.set-dropdown-container')) setSetDropdownOpen(false)
    }
    document.addEventListener('mousedown', handler)
    return () => document.removeEventListener('mousedown', handler)
  }, [setDropdownOpen])

  const doSearch = useCallback(async () => {
    setLoading(true)
    setPage(1)
    try {
      const res = await searchCards({
        name: query || undefined,
        type: typeFilter || undefined,
        color: colorFilter || undefined,
        set: setFilter.length > 0 ? setFilter.join(',') : undefined,
        page: 1, limit: 40,
      })
      setResults(res.cards)
      setTotal(res.total)
      setHasMore(res.cards.length < res.total)
    } catch (e) { console.error('Search failed:', e) }
    finally { setLoading(false) }
  }, [query, typeFilter, colorFilter, setFilter])

  const loadMore = useCallback(async () => {
    if (loading || !hasMore) return
    setLoading(true)
    const nextPage = page + 1
    try {
      const res = await searchCards({
        name: query || undefined,
        type: typeFilter || undefined,
        color: colorFilter || undefined,
        set: setFilter.length > 0 ? setFilter.join(',') : undefined,
        page: nextPage, limit: 40,
      })
      setResults(prev => [...prev, ...res.cards])
      setPage(nextPage)
      setHasMore(results.length + res.cards.length < res.total)
    } catch (e) { console.error('Load more failed:', e) }
    finally { setLoading(false) }
  }, [loading, hasMore, page, query, typeFilter, colorFilter, setFilter, results.length])

  useEffect(() => { doSearch() }, [doSearch])

  useEffect(() => {
    if (observerRef.current) observerRef.current.disconnect()
    observerRef.current = new IntersectionObserver(
      (entries) => { if (entries[0].isIntersecting && hasMore && !loading) loadMore() },
      { threshold: 0.1 }
    )
    if (sentinelRef.current) observerRef.current.observe(sentinelRef.current)
    return () => observerRef.current?.disconnect()
  }, [hasMore, loading, loadMore])

  return (
    <div className="h-screen bg-[#0a0a15] text-white flex flex-col overflow-hidden">
      {/* Header */}
      <div className="flex items-center justify-between px-4 py-2 bg-[#1a1a2e] border-b border-[#333]">
        <div className="flex items-center gap-4">
          <Link to="/decks" className="text-gray-400 hover:text-white">← Decks</Link>
          <h1 className="text-lg font-bold">
            {currentDeck.name || 'New Deck'} — <span className="text-gray-400 font-normal">Add Cards</span>
          </h1>
        </div>
      </div>

      {/* Search & Filters */}
      <div className="flex gap-2 p-2 bg-[#12122a] border-b border-[#333]">
        <input type="text" placeholder="🔍 Search cards..." value={query}
          onChange={e => setQuery(e.target.value)}
          className="flex-1 bg-[#0a0a15] border border-[#444] text-white px-3 py-1.5 rounded text-sm focus:border-[#c9a227] outline-none" />
        <select value={typeFilter} onChange={e => setTypeFilter(e.target.value)}
          className="bg-[#0a0a15] border border-[#444] text-white text-sm px-2 py-1 rounded">
          <option value="">All Types</option>
          <option value="creature">Creature</option>
          <option value="instant">Instant</option>
          <option value="sorcery">Sorcery</option>
          <option value="enchantment">Enchantment</option>
          <option value="artifact">Artifact</option>
          <option value="land">Land</option>
          <option value="planeswalker">Planeswalker</option>
        </select>
        <select value={colorFilter} onChange={e => setColorFilter(e.target.value)}
          className="bg-[#0a0a15] border border-[#444] text-white text-sm px-2 py-1 rounded">
          <option value="">All Colors</option>
          <option value="W">White</option>
          <option value="U">Blue</option>
          <option value="B">Black</option>
          <option value="R">Red</option>
          <option value="G">Green</option>
        </select>
        <div className="relative set-dropdown-container">
          <button onClick={() => setSetDropdownOpen(!setDropdownOpen)}
            className="bg-[#0a0a15] border border-[#444] text-white text-sm px-2 py-1 rounded flex items-center gap-1 min-w-[100px]">
            {setFilter.length === 0 ? 'All Sets' : `${setFilter.length} set${setFilter.length > 1 ? 's' : ''}`}
            <span className="text-xs">▾</span>
          </button>
          {setDropdownOpen && (
            <div className="absolute top-full right-0 mt-1 bg-[#1a1a2e] border border-[#444] rounded shadow-xl z-50 w-[250px] max-h-[400px] flex flex-col">
              <div className="p-2 border-b border-[#333]">
                <input autoFocus type="text" placeholder="Search sets..." value={setSearch}
                  onChange={e => setSetSearch(e.target.value)}
                  className="w-full bg-[#0a0a15] border border-[#444] text-white text-sm px-2 py-1 rounded outline-none focus:border-[#c9a227]" />
              </div>
              {setFilter.length > 0 && (
                <button onClick={() => setSetFilter([])}
                  className="px-3 py-1 text-xs text-red-400 hover:bg-[#0a0a15] text-left border-b border-[#333]">
                  Clear all ({setFilter.length})
                </button>
              )}
              <div className="overflow-y-auto flex-1">
                {sets.filter(s => s.name.toLowerCase().includes(setSearch.toLowerCase())).map(s => (
                  <label key={s.code} className="flex items-center gap-2 px-3 py-1 hover:bg-[#0a0a15] cursor-pointer text-sm">
                    <input type="checkbox" checked={setFilter.includes(s.code)}
                      onChange={() => setSetFilter(prev => prev.includes(s.code) ? prev.filter(c => c !== s.code) : [...prev, s.code])}
                      className="accent-[#c9a227]" />
                    <span className="text-gray-300 truncate">{s.name}</span>
                  </label>
                ))}
              </div>
            </div>
          )}
        </div>
      </div>

      {/* Results count */}
      <div className="px-3 py-1 text-xs text-gray-500">
        {loading && results.length === 0 ? 'Searching...' : `${total} cards found · Showing ${results.length}`}
      </div>

      {/* Card Grid */}
      <div className="flex-1 overflow-y-auto p-3">
        <div className="grid grid-cols-3 sm:grid-cols-4 md:grid-cols-5 lg:grid-cols-7 xl:grid-cols-8 gap-3">
          {results.map((card, i) => (
            <div key={`${card.id}-${i}`} className="flex flex-col items-center gap-1">
              <CardImage card={card} onClick={() => setSelectedCardIndex(i)} />
              <div className="text-[10px] text-gray-400 truncate w-full text-center">{card.name}</div>
            </div>
          ))}
        </div>
        {hasMore && (
          <div ref={sentinelRef} className="flex justify-center py-6">
            {loading && <div className="text-gray-500 text-sm">Loading more cards...</div>}
          </div>
        )}
      </div>

      {/* Bottom deck bar */}
      <div className="bg-[#1a1a2e] border-t border-[#333] px-4 py-3 flex items-center justify-between">
        <div className="flex items-center gap-4">
          <span className="font-bold">{currentDeck.name || 'New Deck'}</span>
          <span className={`text-sm ${currentDeck.cards.length === maxDeckSize ? 'text-green-400' : currentDeck.cards.length > maxDeckSize ? 'text-red-400' : 'text-gray-400'}`}>
            {currentDeck.cards.length}/{maxDeckSize} cards
          </span>
        </div>
        <div className="flex gap-2">
          <button onClick={() => navigate('/decks/view')}
            className="px-4 py-1.5 bg-[#333] rounded text-sm hover:bg-[#444]">
            View Deck
          </button>
          <button onClick={() => { saveDeck(); navigate('/decks') }}
            disabled={currentDeck.cards.length === 0}
            className="px-4 py-1.5 bg-[#c9a227] text-black font-bold rounded text-sm hover:bg-[#d4ad2e] disabled:opacity-50">
            Save
          </button>
        </div>
      </div>

      {/* Card Modal */}
      {selectedCardIndex !== null && results[selectedCardIndex] && (
        <CardModal
          card={results[selectedCardIndex]}
          onClose={() => setSelectedCardIndex(null)}
          onPrev={() => setSelectedCardIndex(i => i !== null && i > 0 ? i - 1 : i)}
          onNext={() => setSelectedCardIndex(i => i !== null && i < results.length - 1 ? i + 1 : i)}
          onAddToDeck={name => addCardChecked(name)}
          hasPrev={selectedCardIndex > 0}
          hasNext={selectedCardIndex < results.length - 1}
        />
      )}
    </div>
  )
}
