import { Link } from 'react-router-dom'

export default function Home() {
  return (
    <div className="min-h-screen bg-[#0a0a15] flex flex-col items-center justify-center gap-8">
      <h1 className="text-4xl font-bold text-white mb-4">⚔️ MTG Arena</h1>
      <div className="flex gap-8">
        <Link to="/decks" className="bg-[#1a1a2e] border border-[#333] rounded-xl p-8 text-center hover:border-[#c9a227] transition-colors cursor-pointer">
          <div className="text-4xl mb-3">🃏</div>
          <div className="text-white font-bold text-lg">Decks</div>
          <div className="text-gray-500 text-sm mt-1">Build & manage decks</div>
        </Link>
        <Link to="/play" className="bg-[#1a1a2e] border border-[#c9a227] rounded-xl p-8 text-center hover:bg-[#1a1a3e] transition-colors cursor-pointer">
          <div className="text-4xl mb-3">⚔️</div>
          <div className="text-[#c9a227] font-bold text-lg">Play</div>
          <div className="text-gray-500 text-sm mt-1">Start a game</div>
        </Link>
        <Link to="/decks" className="bg-[#1a1a2e] border border-[#333] rounded-xl p-8 text-center hover:border-[#c9a227] transition-colors cursor-pointer">
          <div className="text-4xl mb-3">📚</div>
          <div className="text-white font-bold text-lg">Collection</div>
          <div className="text-gray-500 text-sm mt-1">Browse all cards</div>
        </Link>
      </div>
      <div className="text-gray-600 text-sm mt-8">MTG Arena — Rules Engine</div>
    </div>
  )
}
