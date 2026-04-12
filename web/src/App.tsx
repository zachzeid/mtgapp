import { BrowserRouter, Routes, Route } from 'react-router-dom'
import Home from './pages/Home'
import DeckBuilder from './pages/DeckBuilder'
import Play from './pages/Play'
import GameBoard from './pages/GameBoard'

export default function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route path="/" element={<Home />} />
        <Route path="/decks" element={<DeckBuilder />} />
        <Route path="/play" element={<Play />} />
        <Route path="/game/:roomCode" element={<GameBoard />} />
      </Routes>
    </BrowserRouter>
  )
}
