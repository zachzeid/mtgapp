import { BrowserRouter, Routes, Route } from 'react-router-dom'
import Home from './pages/Home'
import DeckManager from './pages/DeckManager'
import DeckEditor from './pages/DeckEditor'
import DeckView from './pages/DeckView'
import Play from './pages/Play'
import GameBoard from './pages/GameBoard'

export default function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route path="/" element={<Home />} />
        <Route path="/decks" element={<DeckManager />} />
        <Route path="/decks/edit" element={<DeckEditor />} />
        <Route path="/decks/view" element={<DeckView />} />
        <Route path="/play" element={<Play />} />
        <Route path="/game/:roomCode" element={<GameBoard />} />
      </Routes>
    </BrowserRouter>
  )
}
