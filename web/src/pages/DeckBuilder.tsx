import { useEffect, useState, useCallback, useRef } from 'react'
import { Link } from 'react-router-dom'
import { searchCards } from '../api/cards'
import { useDeckStore } from '../stores/deckStore'
import CardImage from '../components/CardImage'
import type { CardSearchResult } from '../types/game'

export default function DeckBuilder() {
  const [query, setQuery] = useState('')
  const [typeFilter, setTypeFilter] = useState('')
  const [colorFilter, setColorFilter] = useState('')
  const [results, setResults] = useState<CardSearchResult[]>([])
  const [total, setTotal] = useState(0)
  const [page, setPage] = useState(1)
  const [loading, setLoading] = useState(false)
  const [hasMore, setHasMore] = useState(true)
  const scrollRef = useRef<HTMLDivElement>(null)
  const observerRef = useRef<IntersectionObserver | null>(null)
  const sentinelRef = useRef<HTMLDivElement>(null)

  const { currentDeck, addCard, removeCard, setDeckName, saveDeck, loadDeck, newDeck, savedDecks, loadSavedDecks } = useDeckStore()

  useEffect(() => {
    loadSavedDecks()
  }, [loadSavedDecks])

  // Initial search and filter changes — reset results
  const doSearch = useCallback(async () => {
    setLoading(true)
    setPage(1)
    try {
      const res = await searchCards({
        name: query || undefined,
        type: typeFilter || undefined,
        color: colorFilter || undefined,
        page: 1,
        limit: 40,
      })
      setResults(res.cards)
      setTotal(res.total)
      setHasMore(res.cards.length < res.total)
    } catch (e) {
      console.error('Search failed:', e)
    } finally {
      setLoading(false)
    }
  }, [query, typeFilter, colorFilter])

  // Load more for infinite scroll
  const loadMore = useCallback(async () => {
    if (loading || !hasMore) return
    setLoading(true)
    const nextPage = page + 1
    try {
      const res = await searchCards({
        name: query || undefined,
        type: typeFilter || undefined,
        color: colorFilter || undefined,
        page: nextPage,
        limit: 40,
      })
      setResults(prev => [...prev, ...res.cards])
      setPage(nextPage)
      setHasMore(results.length + res.cards.length < res.total)
    } catch (e) {
      console.error('Load more failed:', e)
    } finally {
      setLoading(false)
    }
  }, [loading, hasMore, page, query, typeFilter, colorFilter, results.length])

  useEffect(() => {
    doSearch()
  }, [doSearch])

  // Intersection observer for infinite scroll
  useEffect(() => {
    if (observerRef.current) observerRef.current.disconnect()

    observerRef.current = new IntersectionObserver(
      (entries) => {
        if (entries[0].isIntersecting && hasMore && !loading) {
          loadMore()
        }
      },
      { threshold: 0.1 }
    )

    if (sentinelRef.current) {
      observerRef.current.observe(sentinelRef.current)
    }

    return () => observerRef.current?.disconnect()
  }, [hasMore, loading, loadMore])

  // Group deck cards by name with count
  const grouped = currentDeck.cards.reduce<Record<string, number>>((acc, name) => {
    acc[name] = (acc[name] || 0) + 1
    return acc
  }, {})

  return (
    <div className="min-h-screen bg-[#0a0a15] text-white flex flex-col">
      {/* Header */}
      <div className="flex items-center justify-between px-4 py-2 bg-[#1a1a2e] border-b border-[#333]">
        <div className="flex items-center gap-4">
          <Link to="/" className="text-gray-400 hover:text-white">← Home</Link>
          <h1 className="text-lg font-bold">Deck Builder</h1>
        </div>
        <div className="flex items-center gap-2">
          {savedDecks.length > 0 && (
            <select
              className="bg-[#0a0a15] border border-[#444] text-white text-sm px-2 py-1 rounded"
              onChange={(e) => loadDeck(Number(e.target.value))}
              defaultValue=""
            >
              <option value="" disabled>Load deck...</option>
              {savedDecks.map((d, i) => (
                <option key={i} value={i}>{d.name} ({d.cards.length})</option>
              ))}
            </select>
          )}
          <button onClick={newDeck} className="px-3 py-1 bg-[#333] rounded text-sm hover:bg-[#444]">New</button>
        </div>
      </div>

      <div className="flex flex-1 overflow-hidden">
        {/* Card Browser (left) */}
        <div className="flex-[2] flex flex-col border-r border-[#333]">
          {/* Search & Filters */}
          <div className="flex gap-2 p-2 bg-[#12122a] border-b border-[#333]">
            <input
              type="text"
              placeholder="🔍 Search cards..."
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              className="flex-1 bg-[#0a0a15] border border-[#444] text-white px-3 py-1.5 rounded text-sm focus:border-[#c9a227] outline-none"
            />
            <select
              value={typeFilter}
              onChange={(e) => setTypeFilter(e.target.value)}
              className="bg-[#0a0a15] border border-[#444] text-white text-sm px-2 py-1 rounded"
            >
              <option value="">All Types</option>
              <option value="creature">Creature</option>
              <option value="instant">Instant</option>
              <option value="sorcery">Sorcery</option>
              <option value="enchantment">Enchantment</option>
              <option value="artifact">Artifact</option>
              <option value="land">Land</option>
              <option value="planeswalker">Planeswalker</option>
            </select>
            <select
              value={colorFilter}
              onChange={(e) => setColorFilter(e.target.value)}
              className="bg-[#0a0a15] border border-[#444] text-white text-sm px-2 py-1 rounded"
            >
              <option value="">All Colors</option>
              <option value="W">White</option>
              <option value="U">Blue</option>
              <option value="B">Black</option>
              <option value="R">Red</option>
              <option value="G">Green</option>
            </select>
          </div>

          {/* Results info */}
          <div className="px-3 py-1 text-xs text-gray-500">
            {loading && results.length === 0 ? 'Searching...' : `${total} cards found · Showing ${results.length}`}
          </div>

          {/* Card Grid — infinite scroll */}
          <div ref={scrollRef} className="flex-1 overflow-y-auto p-2">
            <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-2">
              {results.map((card, i) => (
                <div key={`${card.id}-${i}`} className="flex flex-col items-center gap-1">
                  <CardImage
                    card={card}
                    onClick={() => addCard(card.name)}
                  />
                  <div className="text-[10px] text-gray-400 truncate w-full text-center">{card.name}</div>
                </div>
              ))}
            </div>

            {/* Sentinel for infinite scroll */}
            {hasMore && (
              <div ref={sentinelRef} className="flex justify-center py-6">
                {loading && <div className="text-gray-500 text-sm">Loading more cards...</div>}
              </div>
            )}

            {!hasMore && results.length > 0 && (
              <div className="text-center py-4 text-gray-600 text-sm">All {total} cards loaded</div>
            )}
          </div>
        </div>

        {/* Deck List (right) */}
        <div className="flex-1 flex flex-col min-w-[280px] max-w-[400px]">
          {/* Deck header */}
          <div className="p-3 bg-[#1a1a2e] border-b border-[#333]">
            <div className="flex items-center justify-between">
              <input
                type="text"
                value={currentDeck.name}
                onChange={(e) => setDeckName(e.target.value)}
                className="bg-transparent text-white font-bold text-lg outline-none border-b border-transparent focus:border-[#c9a227]"
              />
              <span className="text-gray-400 text-sm">{currentDeck.cards.length}/60</span>
            </div>
          </div>

          {/* Card list */}
          <div className="flex-1 overflow-y-auto p-2 text-sm">
            {Object.entries(grouped).length === 0 ? (
              <div className="text-gray-500 text-center mt-8">Click cards to add them to your deck</div>
            ) : (
              Object.entries(grouped)
                .sort(([a], [b]) => a.localeCompare(b))
                .map(([name, count]) => (
                  <div
                    key={name}
                    className="flex items-center justify-between py-1 px-2 hover:bg-[#1a1a2e] rounded cursor-pointer group"
                    onClick={() => removeCard(name)}
                  >
                    <span>
                      <span className="text-[#c9a227] mr-1">{count}x</span>
                      {name}
                    </span>
                    <span className="text-red-400 opacity-0 group-hover:opacity-100 text-xs">remove</span>
                  </div>
                ))
            )}
          </div>

          {/* Save button */}
          <div className="p-3 bg-[#1a1a2e] border-t border-[#333]">
            <button
              onClick={saveDeck}
              className="w-full py-2 bg-[#c9a227] text-black font-bold rounded hover:bg-[#d4ad2e] transition-colors"
            >
              Save Deck
            </button>
          </div>
        </div>
      </div>
    </div>
  )
}
