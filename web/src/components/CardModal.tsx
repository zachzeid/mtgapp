import type { CardSearchResult } from '../types/game'
import ManaSymbols from './ManaSymbols'
import { useEffect, useState } from 'react'
import { searchCards } from '../api/cards'

interface CardModalProps {
  card: CardSearchResult | { name: string; [key: string]: any }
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
  const [fullCard, setFullCard] = useState<CardSearchResult | null>(null)
  const [imgFailed, setImgFailed] = useState(false)

  // If the card is missing details (from deck view), fetch them
  useEffect(() => {
    setImgFailed(false)
    setFullCard(null)

    const hasDetails = card && 'oracle_text' in card && card.oracle_text
    if (!hasDetails && card?.name) {
      searchCards({ name: card.name, limit: 1 }).then(res => {
        if (res.cards.length > 0) {
          setFullCard(res.cards[0])
        }
      }).catch(() => {})
    }
  }, [card?.name])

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

  // Use fetched details if available, otherwise use what we have
  const displayCard = fullCard || card as CardSearchResult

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
          {!imgFailed ? (
            <img
              src={scryfallImageUrl(card.name)}
              alt={card.name}
              className="w-[300px] h-[418px] rounded-lg object-cover shadow-2xl"
              onError={() => setImgFailed(true)}
            />
          ) : (
            <div className="w-[300px] h-[418px] rounded-lg bg-[#1a1a2e] border border-[#444] flex items-center justify-center text-gray-500">
              No image available
            </div>
          )}

          {/* Card details */}
          <div className="bg-[#1a1a2e] rounded-lg p-6 w-[320px] max-h-[418px] overflow-y-auto">
            <h2 className="text-xl font-bold text-white mb-2">{displayCard.name}</h2>

            {displayCard.mana_cost && (
              <div className="mb-3">
                <ManaSymbols cost={displayCard.mana_cost} />
                {displayCard.cmc > 0 && (
                  <span className="text-gray-400 text-sm ml-2">CMC: {displayCard.cmc}</span>
                )}
              </div>
            )}

            {displayCard.type_line && (
              <div className="text-gray-400 text-sm mb-3">{displayCard.type_line}</div>
            )}

            {displayCard.oracle_text && (
              <div className="text-gray-300 text-sm mb-4 whitespace-pre-line leading-relaxed border-t border-[#333] pt-3">
                {displayCard.oracle_text}
              </div>
            )}

            {displayCard.power !== null && displayCard.power !== undefined && (
              <div className="text-white font-bold mb-4">
                {displayCard.power}/{displayCard.toughness}
              </div>
            )}

            {displayCard.loyalty !== null && displayCard.loyalty !== undefined && (
              <div className="text-white font-bold mb-4">
                Loyalty: {displayCard.loyalty}
              </div>
            )}

            {displayCard.keywords && displayCard.keywords.length > 0 && (
              <div className="text-gray-500 text-xs mb-4">
                Keywords: {displayCard.keywords.join(', ')}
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
