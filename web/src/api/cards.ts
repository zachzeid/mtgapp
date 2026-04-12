const API_BASE = ''  // Vite proxy handles /api

export async function searchCards(params: {
  name?: string
  type?: string
  color?: string
  format?: string
  set?: string
  max_cmc?: number
  page?: number
  limit?: number
}): Promise<import('../types/game').SearchResponse> {
  const query = new URLSearchParams()
  if (params.name) query.set('name', params.name)
  if (params.type) query.set('type', params.type)
  if (params.color) query.set('color', params.color)
  if (params.format) query.set('format', params.format)
  if (params.set) query.set('set', params.set)
  if (params.max_cmc !== undefined) query.set('max_cmc', String(params.max_cmc))
  if (params.page) query.set('page', String(params.page))
  if (params.limit) query.set('limit', String(params.limit))

  const res = await fetch(`${API_BASE}/api/cards?${query}`)
  if (!res.ok) throw new Error(`Search failed: ${res.statusText}`)
  return res.json()
}

export async function fetchSets(): Promise<{ code: string; name: string }[]> {
  const res = await fetch(`${API_BASE}/api/sets`)
  if (!res.ok) throw new Error(`Failed to fetch sets: ${res.statusText}`)
  return res.json()
}

export async function getCard(id: number): Promise<import('../types/game').CardSearchResult> {
  const res = await fetch(`${API_BASE}/api/cards/${id}`)
  if (!res.ok) throw new Error(`Card not found: ${res.statusText}`)
  return res.json()
}

export async function getCardPrintings(id: number): Promise<import('../types/game').PrintingInfo[]> {
  const res = await fetch(`${API_BASE}/api/cards/${id}/printings`)
  if (!res.ok) throw new Error(`Printings not found: ${res.statusText}`)
  return res.json()
}

export async function autocomplete(query: string): Promise<{ suggestions: { id: number; name: string }[] }> {
  const res = await fetch(`${API_BASE}/api/cards/autocomplete?q=${encodeURIComponent(query)}`)
  if (!res.ok) throw new Error(`Autocomplete failed: ${res.statusText}`)
  return res.json()
}

// Image URL cache
const imageCache = new Map<number, string | null>()

export async function getCardImageUrl(id: number): Promise<string | null> {
  if (imageCache.has(id)) return imageCache.get(id)!

  try {
    const printings = await getCardPrintings(id)
    const imageUri = printings.find(p => p.image_uri)?.image_uri ?? null
    imageCache.set(id, imageUri)
    return imageUri
  } catch {
    imageCache.set(id, null)
    return null
  }
}
