import { Link, useParams } from 'react-router-dom'

export default function GameBoard() {
  const { roomCode } = useParams()
  return (
    <div className="min-h-screen bg-[#0a0a15] text-white p-4">
      <Link to="/play" className="text-gray-400 hover:text-white mb-4 inline-block">← Leave Game</Link>
      <h1 className="text-2xl font-bold mb-4">Game: {roomCode}</h1>
      <p className="text-gray-500">Coming soon...</p>
    </div>
  )
}
