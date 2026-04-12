import { useEffect, useState } from 'react'
import { getCardImageUrl } from '../api/cards'
import type { CardSearchResult } from '../types/game'

interface CardImageProps {
  card: CardSearchResult | { id: number; name: string; mana_cost?: string; power?: number | null; toughness?: number | null; type_line?: string }
  size?: 'small' | 'normal'
  className?: string
  onClick?: () => void
}

export default function CardImage({ card, size = 'normal', className = '', onClick }: CardImageProps) {
  const [imageUrl, setImageUrl] = useState<string | null>(null)
  const [loading, setLoading] = useState(true)

  useEffect(() => {
    let cancelled = false
    getCardImageUrl(card.id).then((url) => {
      if (!cancelled) {
        setImageUrl(url)
        setLoading(false)
      }
    })
    return () => { cancelled = true }
  }, [card.id])

  const sizeClass = size === 'small' ? 'w-[73px] h-[102px]' : 'w-[122px] h-[170px]'

  if (loading) {
    return (
      <div className={`${sizeClass} bg-[#1a1a2e] border border-[#333] rounded animate-pulse ${className}`}
           onClick={onClick} />
    )
  }

  if (imageUrl) {
    return (
      <img
        src={imageUrl}
        alt={card.name}
        className={`${sizeClass} rounded object-cover cursor-pointer hover:ring-2 hover:ring-[#c9a227] transition-all ${className}`}
        onClick={onClick}
        loading="lazy"
      />
    )
  }

  // Text fallback
  return (
    <div
      className={`${sizeClass} bg-[#1a1a2e] border border-[#444] rounded p-1 flex flex-col justify-between cursor-pointer hover:border-[#c9a227] transition-colors text-[8px] leading-tight ${className}`}
      onClick={onClick}
    >
      <div className="font-bold text-white truncate">{card.name}</div>
      {'mana_cost' in card && card.mana_cost && (
        <div className="text-gray-400">{card.mana_cost}</div>
      )}
      {'type_line' in card && (
        <div className="text-gray-500 truncate">{card.type_line}</div>
      )}
      {'power' in card && card.power !== null && card.power !== undefined && (
        <div className="text-white text-right">{card.power}/{('toughness' in card) ? card.toughness : '?'}</div>
      )}
    </div>
  )
}
