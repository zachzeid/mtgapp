import type { CardSearchResult } from '../types/game'
import ManaSymbols from './ManaSymbols'
import { useEffect } from 'react'

interface CardModalProps {
  card: CardSearchResult
  onClose: () => void
  onPrev: () => void
  onNext: () => void
  onAddToDeck: (name: string) => void
  hasPrev: boolean
  hasNext: boolean
}

function scryfallImageUrl(name: string): string {
  let cleanName = name
  if (cleanName.startsWith('A-')) cleanName = cleanName.slice(2)
  if (cleanName.includes(' // ')) cleanName = cleanName.split(' // ')[0]
  return `https://api.scryfall.com/cards/named?fuzzy=${encodeURIComponent(cleanName)}&format=image&version=large`
}

export default function CardModal({ card, onClose, onPrev, onNext, onAddToDeck, hasPrev, hasNext }: CardModalProps) {
  useEffect(() => {
    const handleKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose()
      if (e.key === 'ArrowLeft' && hasPrev) onPrev()
      if (e.key === 'ArrowRight' && hasNext) onNext()
      if (e.key === 'Enter') onAddToDeck(card.name)
    }
    window.addEventListener('keydown', handleKey)
    return () => window.removeEventListener('keydown', handleKey)
  }, [card, onClose, onPrev, onNext, onAddToDeck, hasPrev, hasNext])

  return (
    <div className="fixed inset-0 bg-black/80 flex items-center justify-center z-50" onClick={onClose}>
      <div className="flex items-center gap-4" onClick={e => e.stopPropagation()}>
        {/* Prev button */}
        <button
          onClick={onPrev}
          disabled={!hasPrev}
          className="text-4xl text-white/50 hover:text-white disabled:opacity-20 px-2"
        >
          ‹
        </button>

        {/* Card content */}
        <div className="flex gap-6 items-start">
          {/* Card image */}
          <img
            src={scryfallImageUrl(card.name)}
            alt={card.name}
            className="w-[300px] h-[418px] rounded-lg object-cover shadow-2xl"
            onError={(e) => {
              (e.target as HTMLImageElement).style.display = 'none'
            }}
          />

          {/* Card details */}
          <div className="bg-[#1a1a2e] rounded-lg p-6 w-[320px] max-h-[418px] overflow-y-auto">
            <h2 className="text-xl font-bold text-white mb-2">{card.name}</h2>
            <div className="mb-3">
              <ManaSymbols cost={card.mana_cost} />
              <span className="text-gray-400 text-sm ml-2">CMC: {card.cmc}</span>
            </div>
            <div className="text-gray-400 text-sm mb-3">{card.type_line}</div>

            {card.oracle_text && (
              <div className="text-gray-300 text-sm mb-4 whitespace-pre-line leading-relaxed border-t border-[#333] pt-3">
                {card.oracle_text}
              </div>
            )}

            {card.power !== null && (
              <div className="text-white font-bold mb-4">
                {card.power}/{card.toughness}
              </div>
            )}

            {card.loyalty !== null && (
              <div className="text-white font-bold mb-4">
                Loyalty: {card.loyalty}
              </div>
            )}

            {card.keywords.length > 0 && (
              <div className="text-gray-500 text-xs mb-4">
                Keywords: {card.keywords.join(', ')}
              </div>
            )}

            <button
              onClick={() => onAddToDeck(card.name)}
              className="w-full py-2 bg-[#c9a227] text-black font-bold rounded hover:bg-[#d4ad2e] transition-colors"
            >
              Add to Deck
            </button>

            <div className="text-gray-600 text-xs mt-3 text-center">
              ← → arrows to browse · Enter to add · Esc to close
            </div>
          </div>
        </div>

        {/* Next button */}
        <button
          onClick={onNext}
          disabled={!hasNext}
          className="text-4xl text-white/50 hover:text-white disabled:opacity-20 px-2"
        >
          ›
        </button>
      </div>
    </div>
  )
}
