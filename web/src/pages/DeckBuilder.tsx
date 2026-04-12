import { useEffect, useState, useCallback, useRef } from 'react'
import { Link } from 'react-router-dom'
import { searchCards, fetchSets } from '../api/cards'
import { useDeckStore } from '../stores/deckStore'
import CardImage from '../components/CardImage'
import CardModal from '../components/CardModal'
import type { CardSearchResult } from '../types/game'

const FORMATS = [
  { value: 'standard', label: 'Standard (60 cards)' },
  { value: 'modern', label: 'Modern (60 cards)' },
  { value: 'pioneer', label: 'Pioneer (60 cards)' },
  { value: 'legacy', label: 'Legacy (60 cards)' },
  { value: 'vintage', label: 'Vintage (60 cards)' },
  { value: 'pauper', label: 'Pauper (60 cards)' },
  { value: 'commander', label: 'Commander / EDH (100 cards)' },
]

const COLOR_OPTIONS = [
  { value: 'W', label: 'White', emoji: '☀️' },
  { value: 'U', label: 'Blue', emoji: '💧' },
  { value: 'B', label: 'Black', emoji: '💀' },
  { value: 'R', label: 'Red', emoji: '🔥' },
  { value: 'G', label: 'Green', emoji: '🌲' },
]

export default function DeckBuilder() {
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
  const scrollRef = useRef<HTMLDivElement>(null)
  const observerRef = useRef<IntersectionObserver | null>(null)
  const sentinelRef = useRef<HTMLDivElement>(null)

  const [genFormat, setGenFormat] = useState('standard')
  const [genColors, setGenColors] = useState<string[]>(['R', 'G'])
  const [generating, setGenerating] = useState(false)
  const [saveMessage, setSaveMessage] = useState('')

  const [renamingIndex, setRenamingIndex] = useState<number | null>(null)
  const [renameValue, setRenameValue] = useState('')

  const { currentDeck, addCard, removeCard, setDeck, setDeckName, saveDeck, loadDeck, deleteDeck, renameDeck, newDeck, savedDecks, loadSavedDecks } = useDeckStore()

  useEffect(() => {
    loadSavedDecks()
  }, [loadSavedDecks])

  useEffect(() => {
    fetchSets().then(setSets).catch(() => {})
  }, [])

  // Close set dropdown when clicking outside
  useEffect(() => {
    if (!setDropdownOpen) return
    const handler = (e: MouseEvent) => {
      const target = e.target as HTMLElement
      if (!target.closest('.set-dropdown-container')) {
        setSetDropdownOpen(false)
      }
    }
    document.addEventListener('mousedown', handler)
    return () => document.removeEventListener('mousedown', handler)
  }, [setDropdownOpen])

  const [deckCommander, setDeckCommander] = useState<string | null>(null)

  const generateDeck = async () => {
    setGenerating(true)
    try {
      const colors = genColors.join(',')
      const res = await fetch(`/api/decks/generate?format=${genFormat}&colors=${colors}`)
      const data = await res.json()
      setDeck(data.name, data.cards, data.format)
      // Update card type cache from server response
      if (data.card_types) {
        setCardTypeCache(prev => ({ ...prev, ...data.card_types }))
      }
      // Track commander
      setDeckCommander(data.commander || null)
    } catch (e) {
      console.error('Deck generation failed:', e)
    } finally {
      setGenerating(false)
    }
  }

  const toggleColor = (c: string) => {
    setGenColors(prev =>
      prev.includes(c) ? prev.filter(x => x !== c) : [...prev, c]
    )
  }

  // Initial search and filter changes — reset results
  const doSearch = useCallback(async () => {
    setLoading(true)
    setPage(1)
    try {
      const res = await searchCards({
        name: query || undefined,
        type: typeFilter || undefined,
        color: colorFilter || undefined,
        set: setFilter.length > 0 ? setFilter.join(',') : undefined,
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
  }, [query, typeFilter, colorFilter, setFilter])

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
        set: setFilter.length > 0 ? setFilter.join(',') : undefined,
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
  }, [loading, hasMore, page, query, typeFilter, colorFilter, setFilter, results.length])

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

  const basicLands = ['Forest', 'Island', 'Mountain', 'Plains', 'Swamp']
  const isCommander = currentDeck.format === 'commander'
  const maxDeckSize = isCommander ? 100 : 60
  const maxCopies = isCommander ? 1 : 4

  // Build card type lookup from search results
  const [cardTypeCache, setCardTypeCache] = useState<Record<string, string>>({})
  useEffect(() => {
    const newCache: Record<string, string> = { ...cardTypeCache }
    for (const card of results) {
      if (!newCache[card.name]) {
        newCache[card.name] = card.type_line
      }
    }
    // Basic lands
    for (const land of ['Forest', 'Island', 'Mountain', 'Plains', 'Swamp']) {
      newCache[land] = 'Basic Land'
    }
    setCardTypeCache(newCache)
  }, [results])

  // Fetch types for deck cards not in cache (survives page refresh)
  useEffect(() => {
    const missing = [...new Set(currentDeck.cards)].filter(name => !cardTypeCache[name] && !basicLands.includes(name))
    if (missing.length === 0) return

    Promise.all(
      missing.map(name =>
        searchCards({ name, limit: 1 }).then(res => {
          if (res.cards.length > 0) {
            return { name, type_line: res.cards[0].type_line }
          }
          return null
        }).catch(() => null)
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
  }, [currentDeck.cards.join(',')]) // eslint-disable-line react-hooks/exhaustive-deps

  const [deckView, setDeckView] = useState<'list' | 'cards'>('list')
  const [deckCardIndex, setDeckCardIndex] = useState<number | null>(null)

  // Group deck cards by name with count
  const grouped = currentDeck.cards.reduce<Record<string, number>>((acc, name) => {
    acc[name] = (acc[name] || 0) + 1
    return acc
  }, {})

  // Group by card type category
  const getCategory = (name: string): string => {
    // Commander is explicitly tracked
    if (deckCommander && name === deckCommander) return 'Commander'
    if (basicLands.includes(name)) return 'Lands'
    const typeLine = cardTypeCache[name] || ''
    const tl = typeLine.toLowerCase()
    if (tl.includes('land')) return 'Lands'
    if (tl.includes('creature')) return 'Creatures'
    if (tl.includes('instant')) return 'Instants'
    if (tl.includes('sorcery')) return 'Sorceries'
    if (tl.includes('enchantment')) return 'Enchantments'
    if (tl.includes('artifact')) return 'Artifacts'
    if (tl.includes('planeswalker')) return 'Planeswalkers'
    if (typeLine) return 'Other'
    return 'Other'
  }

  const categoryOrder = ['Commander', 'Creatures', 'Instants', 'Sorceries', 'Enchantments', 'Artifacts', 'Planeswalkers', 'Lands', 'Other']
  const categorized = Object.entries(grouped).reduce<Record<string, [string, number][]>>((acc, [name, count]) => {
    const cat = getCategory(name)
    if (!acc[cat]) acc[cat] = []
    acc[cat].push([name, count])
    return acc
  }, {})

  // Deck validation
  const deckErrors: string[] = []
  if (currentDeck.cards.length > maxDeckSize) {
    deckErrors.push(`Too many cards: ${currentDeck.cards.length}/${maxDeckSize}`)
  }
  if (currentDeck.cards.length > 0 && currentDeck.cards.length < maxDeckSize) {
    deckErrors.push(`Need ${maxDeckSize - currentDeck.cards.length} more cards`)
  }
  // Check copy limits (basic lands exempt)
  for (const [name, count] of Object.entries(grouped)) {
    if (!basicLands.includes(name) && count > maxCopies) {
      deckErrors.push(`${name}: ${count}/${maxCopies} copies (max ${maxCopies})`)
    }
  }
  const canSave = currentDeck.cards.length > 0 && currentDeck.cards.length <= maxDeckSize &&
    Object.entries(grouped).every(([name, count]) => basicLands.includes(name) || count <= maxCopies)

  // Prevent adding more than max copies
  const addCardChecked = (name: string) => {
    if (currentDeck.cards.length >= maxDeckSize) return
    const current = grouped[name] || 0
    if (!basicLands.includes(name) && current >= maxCopies) return
    addCard(name)
  }

  return (
    <div className="h-screen bg-[#0a0a15] text-white flex flex-col overflow-hidden">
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
              onChange={(e) => {
                const idx = Number(e.target.value)
                if (idx >= 0) loadDeck(idx)
              }}
              value=""
            >
              <option value="" disabled>Load deck...</option>
              {savedDecks.map((d, i) => (
                <option key={i} value={i}>{d.name || 'Untitled'} ({d.cards.length})</option>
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
            <div className="relative set-dropdown-container">
              <button
                onClick={() => setSetDropdownOpen(!setDropdownOpen)}
                className="bg-[#0a0a15] border border-[#444] text-white text-sm px-2 py-1 rounded flex items-center gap-1 min-w-[120px]"
              >
                {setFilter.length === 0
                  ? 'All Sets'
                  : `${setFilter.length} set${setFilter.length > 1 ? 's' : ''}`}
                <span className="text-xs">▾</span>
              </button>
              {setDropdownOpen && (
                <div className="absolute top-full right-0 mt-1 bg-[#1a1a2e] border border-[#444] rounded shadow-xl z-50 w-[250px] max-h-[400px] flex flex-col">
                  <div className="p-2 border-b border-[#333]">
                    <input
                      autoFocus
                      type="text"
                      placeholder="Search sets..."
                      value={setSearch}
                      onChange={(e) => setSetSearch(e.target.value)}
                      className="w-full bg-[#0a0a15] border border-[#444] text-white text-sm px-2 py-1 rounded outline-none focus:border-[#c9a227]"
                    />
                  </div>
                  {setFilter.length > 0 && (
                    <button
                      onClick={() => setSetFilter([])}
                      className="px-3 py-1 text-xs text-red-400 hover:bg-[#0a0a15] text-left border-b border-[#333]"
                    >
                      Clear all ({setFilter.length})
                    </button>
                  )}
                  <div className="overflow-y-auto flex-1">
                    {sets
                      .filter(s => s.name.toLowerCase().includes(setSearch.toLowerCase()))
                      .map(s => (
                        <label
                          key={s.code}
                          className="flex items-center gap-2 px-3 py-1 hover:bg-[#0a0a15] cursor-pointer text-sm"
                        >
                          <input
                            type="checkbox"
                            checked={setFilter.includes(s.code)}
                            onChange={() => {
                              setSetFilter(prev =>
                                prev.includes(s.code)
                                  ? prev.filter(c => c !== s.code)
                                  : [...prev, s.code]
                              )
                            }}
                            className="accent-[#c9a227]"
                          />
                          <span className="text-gray-300 truncate">{s.name}</span>
                          <span className="text-gray-600 text-xs ml-auto">{s.code.toUpperCase()}</span>
                        </label>
                      ))}
                  </div>
                </div>
              )}
            </div>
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
                    onClick={() => setSelectedCardIndex(i)}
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
        <div className="flex-1 flex flex-col min-w-[320px] max-w-[450px] min-h-0">
          {/* Deck header */}
          <div className="p-3 bg-[#1a1a2e] border-b border-[#333]">
            <div className="flex items-center justify-between gap-2">
              <input
                type="text"
                value={currentDeck.name}
                onChange={(e) => setDeckName(e.target.value)}
                placeholder="Deck name (auto-generated if empty)"
                className="flex-1 bg-transparent text-white font-bold text-lg outline-none border-b border-transparent focus:border-[#c9a227] placeholder:text-gray-600 placeholder:font-normal placeholder:text-sm"
              />
              <span className={`text-sm whitespace-nowrap ${currentDeck.cards.length > maxDeckSize ? 'text-red-400 font-bold' : currentDeck.cards.length === maxDeckSize ? 'text-green-400' : 'text-gray-400'}`}>
                {currentDeck.cards.length}/{maxDeckSize}
              </span>
              <div className="flex gap-1">
                <button
                  onClick={() => setDeckView('list')}
                  className={`px-2 py-0.5 rounded text-xs ${deckView === 'list' ? 'bg-[#c9a227] text-black' : 'bg-[#333] text-gray-400'}`}
                >
                  List
                </button>
                <button
                  onClick={() => setDeckView('cards')}
                  className={`px-2 py-0.5 rounded text-xs ${deckView === 'cards' ? 'bg-[#c9a227] text-black' : 'bg-[#333] text-gray-400'}`}
                >
                  Cards
                </button>
              </div>
            </div>
          </div>

          {/* Generate Deck */}
          <div className="p-3 bg-[#12122a] border-b border-[#333]">
            <div className="text-xs text-gray-400 font-bold mb-2">⚡ Generate Deck</div>
            <div className="flex gap-2 mb-2">
              <select
                value={genFormat}
                onChange={(e) => setGenFormat(e.target.value)}
                className="flex-1 bg-[#0a0a15] border border-[#444] text-white text-xs px-2 py-1 rounded"
              >
                {FORMATS.map(f => (
                  <option key={f.value} value={f.value}>{f.label}</option>
                ))}
              </select>
            </div>
            <div className="flex gap-1 mb-2">
              {COLOR_OPTIONS.map(c => (
                <button
                  key={c.value}
                  onClick={() => toggleColor(c.value)}
                  className={`flex-1 py-1 rounded text-xs transition-colors ${
                    genColors.includes(c.value)
                      ? 'bg-[#c9a227] text-black font-bold'
                      : 'bg-[#0a0a15] border border-[#444] text-gray-400'
                  }`}
                  title={c.label}
                >
                  {c.emoji}
                </button>
              ))}
            </div>
            <button
              onClick={generateDeck}
              disabled={generating || genColors.length === 0}
              className="w-full py-1.5 bg-[#333] text-white text-xs rounded hover:bg-[#444] disabled:opacity-50 transition-colors"
            >
              {generating ? 'Generating...' : 'Generate Deck'}
            </button>
          </div>

          {/* Card list — grouped by type or visual grid */}
          <div className="flex-1 overflow-y-auto p-2 text-sm min-h-0">
            {Object.entries(grouped).length === 0 ? (
              <div className="text-gray-500 text-center mt-8">Click cards to add them to your deck</div>
            ) : deckView === 'cards' ? (
              <div className="grid grid-cols-2 sm:grid-cols-3 gap-2 p-1">
                {Object.entries(grouped).map(([name, count], idx) => (
                  <div key={name} className="relative">
                    <CardImage
                      card={{ name }}
                      size="normal"
                      onClick={() => setDeckCardIndex(idx)}
                    />
                    {count > 1 && (
                      <span className="absolute top-1 right-1 bg-[#c9a227] text-black text-[10px] font-bold px-1.5 py-0.5 rounded-full">
                        {count}x
                      </span>
                    )}
                    <div className="text-[9px] text-gray-400 truncate text-center mt-0.5">{name}</div>
                  </div>
                ))}
              </div>
            ) : (
              categoryOrder
                .filter(cat => categorized[cat] && categorized[cat].length > 0)
                .map(cat => {
                  const cards = categorized[cat]
                  const catCount = cards.reduce((sum, [, c]) => sum + c, 0)
                  return (
                    <div key={cat} className="mb-2">
                      <div className="text-[#c9a227] text-xs font-bold mb-0.5 mt-1">
                        {cat} ({catCount})
                      </div>
                      {cards.sort(([a], [b]) => a.localeCompare(b)).map(([name, count]) => (
                        <div
                          key={name}
                          className="flex items-center justify-between py-0.5 px-2 hover:bg-[#1a1a2e] rounded cursor-pointer group"
                          onClick={() => removeCard(name)}
                        >
                          <span>
                            <span className="text-[#c9a227] mr-1">{count}x</span>
                            {name}
                          </span>
                          <span className="text-red-400 opacity-0 group-hover:opacity-100 text-xs">-</span>
                        </div>
                      ))}
                    </div>
                  )
                })
            )}
          </div>

          {/* Deck errors */}
          {deckErrors.length > 0 && currentDeck.cards.length > 0 && (
            <div className="px-3 py-2 bg-[#2a1515] border-t border-red-900 text-xs">
              {deckErrors.map((err, i) => (
                <div key={i} className="text-red-400">⚠ {err}</div>
              ))}
            </div>
          )}

          {/* Save button */}
          <div className="p-3 bg-[#1a1a2e] border-t border-[#333]">
            <button
              onClick={() => {
                saveDeck()
                setSaveMessage('Deck saved!')
                setTimeout(() => setSaveMessage(''), 2000)
              }}
              disabled={!canSave}
              className="w-full py-2 bg-[#c9a227] text-black font-bold rounded hover:bg-[#d4ad2e] transition-colors disabled:opacity-50"
            >
              {saveMessage || 'Save Deck'}
            </button>
          </div>

          {/* Saved decks management */}
          {savedDecks.length > 0 && (
            <div className="border-t border-[#333] max-h-[150px] overflow-y-auto">
              <div className="px-3 py-1 text-xs text-gray-500 font-bold bg-[#12122a]">Saved Decks</div>
              {savedDecks.map((deck, i) => (
                <div key={i} className="flex items-center gap-1 px-2 py-1 hover:bg-[#1a1a2e] group text-xs">
                  {renamingIndex === i ? (
                    <input
                      autoFocus
                      value={renameValue}
                      onChange={(e) => setRenameValue(e.target.value)}
                      onBlur={() => {
                        if (renameValue.trim()) renameDeck(i, renameValue.trim())
                        setRenamingIndex(null)
                      }}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter') {
                          if (renameValue.trim()) renameDeck(i, renameValue.trim())
                          setRenamingIndex(null)
                        }
                        if (e.key === 'Escape') setRenamingIndex(null)
                      }}
                      className="flex-1 bg-[#0a0a15] border border-[#c9a227] text-white px-1 py-0.5 rounded text-xs outline-none"
                    />
                  ) : (
                    <button
                      onClick={() => loadDeck(i)}
                      className="flex-1 text-left text-gray-300 hover:text-white truncate"
                    >
                      {deck.name || 'Untitled'} <span className="text-gray-600">({deck.cards.length})</span>
                    </button>
                  )}
                  <button
                    onClick={() => {
                      setRenamingIndex(i)
                      setRenameValue(deck.name)
                    }}
                    className="text-gray-600 hover:text-[#c9a227] opacity-0 group-hover:opacity-100"
                    title="Rename"
                  >
                    ✏️
                  </button>
                  <button
                    onClick={() => {
                      if (confirm(`Delete "${deck.name || 'Untitled'}"?`)) deleteDeck(i)
                    }}
                    className="text-gray-600 hover:text-red-400 opacity-0 group-hover:opacity-100"
                    title="Delete"
                  >
                    🗑️
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>

      {selectedCardIndex !== null && results[selectedCardIndex] && (
        <CardModal
          card={results[selectedCardIndex]}
          onClose={() => setSelectedCardIndex(null)}
          onPrev={() => setSelectedCardIndex(i => i !== null && i > 0 ? i - 1 : i)}
          onNext={() => setSelectedCardIndex(i => i !== null && i < results.length - 1 ? i + 1 : i)}
          onAddToDeck={(name) => addCardChecked(name)}
          hasPrev={selectedCardIndex > 0}
          hasNext={selectedCardIndex < results.length - 1}
        />
      )}

      {deckCardIndex !== null && (() => {
        const deckCardList: CardSearchResult[] = Object.entries(grouped).map(([name]) => ({
          id: 0,
          name,
          mana_cost: '',
          cmc: 0,
          type_line: cardTypeCache[name] || '',
          oracle_text: '',
          power: null,
          toughness: null,
          loyalty: null,
          keywords: [],
        }))
        const card = deckCardList[deckCardIndex]
        if (!card) return null
        return (
          <CardModal
            card={card}
            onClose={() => setDeckCardIndex(null)}
            onPrev={() => setDeckCardIndex(i => i !== null && i > 0 ? i - 1 : i)}
            onNext={() => setDeckCardIndex(i => i !== null && i < deckCardList.length - 1 ? i + 1 : i)}
            onAddToDeck={(name) => addCardChecked(name)}
            hasPrev={deckCardIndex > 0}
            hasNext={deckCardIndex < deckCardList.length - 1}
          />
        )
      })()}
    </div>
  )
}
