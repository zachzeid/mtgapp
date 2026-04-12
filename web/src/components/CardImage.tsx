import { useState } from 'react'

interface CardImageProps {
  card: { name: string; mana_cost?: string; power?: number | null; toughness?: number | null; type_line?: string }
  size?: 'small' | 'normal'
  className?: string
  onClick?: () => void
}

function scryfallImageUrl(name: string, size: 'small' | 'normal' = 'normal'): string {
  const version = size === 'small' ? 'small' : 'normal'
  // Clean up card names for Scryfall lookup:
  // - "A-CardName" Alchemy prefix → try "CardName"
  // - "Card A // Card B" split cards → use just the first face
  let cleanName = name
  if (cleanName.startsWith('A-')) {
    cleanName = cleanName.slice(2)
  }
  if (cleanName.includes(' // ')) {
    cleanName = cleanName.split(' // ')[0]
  }
  return `https://api.scryfall.com/cards/named?fuzzy=${encodeURIComponent(cleanName)}&format=image&version=${version}`
}

export default function CardImage({ card, size = 'normal', className = '', onClick }: CardImageProps) {
  const [failed, setFailed] = useState(false)

  const sizeClass = size === 'small' ? 'w-[73px] h-[102px]' : 'w-[122px] h-[170px]'

  if (!failed) {
    return (
      <img
        src={scryfallImageUrl(card.name, size)}
        alt={card.name}
        className={`${sizeClass} rounded object-cover cursor-pointer hover:ring-2 hover:ring-[#c9a227] transition-all ${className}`}
        onClick={onClick}
        loading="lazy"
        onError={() => setFailed(true)}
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
      {card.mana_cost && <div className="text-gray-400">{card.mana_cost}</div>}
      {card.type_line && <div className="text-gray-500 truncate">{card.type_line}</div>}
      {card.power !== null && card.power !== undefined && (
        <div className="text-white text-right">{card.power}/{card.toughness}</div>
      )}
    </div>
  )
}
