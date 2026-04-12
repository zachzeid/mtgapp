import { Link } from 'react-router-dom'

export default function DeckBuilder() {
  return (
    <div className="min-h-screen bg-[#0a0a15] text-white p-4">
      <Link to="/" className="text-gray-400 hover:text-white mb-4 inline-block">← Back</Link>
      <h1 className="text-2xl font-bold mb-4">Deck Builder</h1>
      <p className="text-gray-500">Coming soon...</p>
    </div>
  )
}
