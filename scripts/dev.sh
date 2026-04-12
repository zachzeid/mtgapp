#!/usr/bin/env bash
# scripts/dev.sh — Start both the Rust server and React frontend for development.
set -euo pipefail

# Always run from the repo root
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR/.."

# Colors
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

echo -e "${GREEN}MTG Arena — Development Server${NC}"
echo "=============================="
echo ""

# Check prerequisites
if ! command -v cargo &> /dev/null; then
    echo "Error: cargo not found. Install Rust first."
    exit 1
fi

if ! command -v npm &> /dev/null; then
    echo "Error: npm not found. Install Node.js first."
    exit 1
fi

# Check card data
if [ ! -f "data/cards.bin" ]; then
    echo -e "${YELLOW}Card data not found. Running import...${NC}"
    bash scripts/import-cards.sh
    echo ""
fi

# Install web dependencies if needed
if [ ! -d "web/node_modules" ]; then
    echo -e "${YELLOW}Installing web dependencies...${NC}"
    cd web && npm install && cd ..
    echo ""
fi

# Cleanup function
cleanup() {
    echo ""
    echo "Shutting down..."
    kill $SERVER_PID 2>/dev/null || true
    kill $WEB_PID 2>/dev/null || true
    exit 0
}
trap cleanup INT TERM

# Start Rust server
echo -e "${GREEN}Starting Rust server on :8080...${NC}"
cargo run -p mtg-server &
SERVER_PID=$!

# Wait for server to start
sleep 2

# Start React frontend
echo -e "${GREEN}Starting React frontend on :3001...${NC}"
cd web && npm run dev &
WEB_PID=$!
cd ..

echo ""
echo -e "${GREEN}Ready!${NC}"
echo -e "  Frontend: ${YELLOW}http://localhost:3001${NC}"
echo -e "  API:      ${YELLOW}http://localhost:8080${NC}"
echo ""
echo "Press Ctrl+C to stop both servers."

# Wait for either process to exit
wait
