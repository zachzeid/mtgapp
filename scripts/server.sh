#!/usr/bin/env bash
# scripts/server.sh — Manage the MTG Arena server and frontend.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR/.."

GREEN='\033[0;32m'
YELLOW='\033[1;33m'
RED='\033[0;31m'
NC='\033[0m'

SERVER_PID_FILE=".server.pid"
WEB_PID_FILE=".web.pid"

find_server_pid() {
    if [ -f "$SERVER_PID_FILE" ]; then
        local pid
        pid=$(cat "$SERVER_PID_FILE")
        if kill -0 "$pid" 2>/dev/null; then
            echo "$pid"
            return
        fi
        rm -f "$SERVER_PID_FILE"
    fi
    # Fallback: find by process name
    pgrep -f "target/.*mtg-server" 2>/dev/null | head -1 || true
}

find_web_pid() {
    if [ -f "$WEB_PID_FILE" ]; then
        local pid
        pid=$(cat "$WEB_PID_FILE")
        if kill -0 "$pid" 2>/dev/null; then
            echo "$pid"
            return
        fi
        rm -f "$WEB_PID_FILE"
    fi
    pgrep -f "vite.*--port" 2>/dev/null | head -1 || true
}

cmd_status() {
    local server_pid web_pid
    server_pid=$(find_server_pid)
    web_pid=$(find_web_pid)

    echo -e "${GREEN}MTG Arena — Server Status${NC}"
    echo "========================="

    if [ -n "$server_pid" ]; then
        echo -e "  Rust Server:  ${GREEN}Running${NC} (PID $server_pid) — http://localhost:8080"
    else
        echo -e "  Rust Server:  ${RED}Stopped${NC}"
    fi

    if [ -n "$web_pid" ]; then
        echo -e "  React Frontend: ${GREEN}Running${NC} (PID $web_pid) — http://localhost:3001"
    else
        echo -e "  React Frontend: ${RED}Stopped${NC}"
    fi

    # Check card data
    if [ -f "data/cards.bin" ]; then
        local size
        size=$(ls -lh data/cards.bin | awk '{print $5}')
        echo -e "  Card Database:  ${GREEN}Loaded${NC} ($size)"
    else
        echo -e "  Card Database:  ${YELLOW}Not imported${NC} — run: ./scripts/server.sh import"
    fi
    echo ""
}

cmd_start() {
    local what="${1:-all}"

    if [ "$what" = "all" ] || [ "$what" = "server" ]; then
        local existing
        existing=$(find_server_pid)
        if [ -n "$existing" ]; then
            echo -e "${YELLOW}Server already running (PID $existing)${NC}"
        else
            # Check card data
            if [ ! -f "data/cards.bin" ]; then
                echo -e "${YELLOW}Card data not found. Run: ./scripts/server.sh import${NC}"
                echo "Starting server anyway (will use test cards)..."
            fi

            echo -e "${GREEN}Starting Rust server...${NC}"
            source "$HOME/.cargo/env" 2>/dev/null || true
            cargo run -p mtg-server > /tmp/mtg-server.log 2>&1 &
            local pid=$!
            echo "$pid" > "$SERVER_PID_FILE"
            sleep 2

            if kill -0 "$pid" 2>/dev/null; then
                echo -e "  ${GREEN}Server started${NC} (PID $pid) — http://localhost:8080"
            else
                echo -e "  ${RED}Server failed to start!${NC} Check /tmp/mtg-server.log"
                rm -f "$SERVER_PID_FILE"
                return 1
            fi
        fi
    fi

    if [ "$what" = "all" ] || [ "$what" = "web" ]; then
        local existing
        existing=$(find_web_pid)
        if [ -n "$existing" ]; then
            echo -e "${YELLOW}Frontend already running (PID $existing)${NC}"
        else
            # Install deps if needed
            if [ ! -d "web/node_modules" ]; then
                echo "Installing web dependencies..."
                (cd web && npm install)
            fi

            echo -e "${GREEN}Starting React frontend...${NC}"
            (cd web && npm run dev > /tmp/mtg-web.log 2>&1 &)
            local pid=$!
            echo "$pid" > "$WEB_PID_FILE"
            sleep 2

            echo -e "  ${GREEN}Frontend started${NC} — http://localhost:3001"
        fi
    fi

    echo ""
}

cmd_stop() {
    local what="${1:-all}"

    if [ "$what" = "all" ] || [ "$what" = "server" ]; then
        local pid
        pid=$(find_server_pid)
        if [ -n "$pid" ]; then
            echo -e "Stopping server (PID $pid)..."
            kill "$pid" 2>/dev/null || true
            rm -f "$SERVER_PID_FILE"
            echo -e "  ${GREEN}Server stopped${NC}"
        else
            echo "  Server not running"
        fi
    fi

    if [ "$what" = "all" ] || [ "$what" = "web" ]; then
        local pid
        pid=$(find_web_pid)
        if [ -n "$pid" ]; then
            echo -e "Stopping frontend (PID $pid)..."
            kill "$pid" 2>/dev/null || true
            # Also kill any child node processes
            pkill -f "vite.*3001" 2>/dev/null || true
            rm -f "$WEB_PID_FILE"
            echo -e "  ${GREEN}Frontend stopped${NC}"
        else
            echo "  Frontend not running"
        fi
    fi

    echo ""
}

cmd_restart() {
    local what="${1:-all}"
    cmd_stop "$what"
    sleep 1
    cmd_start "$what"
}

cmd_reload() {
    # Rebuild the server and restart it (keeps frontend running)
    echo -e "${GREEN}Rebuilding and reloading server...${NC}"
    source "$HOME/.cargo/env" 2>/dev/null || true

    # Build first to check for errors
    if ! cargo build -p mtg-server 2>&1; then
        echo -e "${RED}Build failed! Server not restarted.${NC}"
        return 1
    fi

    cmd_stop server
    sleep 1
    cmd_start server
    echo -e "${GREEN}Server reloaded.${NC}"
}

cmd_build() {
    echo -e "${GREEN}Building all Rust crates...${NC}"
    source "$HOME/.cargo/env" 2>/dev/null || true
    cargo build --all
    echo ""

    echo -e "${GREEN}Building React frontend...${NC}"
    (cd web && npm run build)
    echo ""

    echo -e "${GREEN}Build complete.${NC}"
}

cmd_import() {
    echo -e "${GREEN}Importing card data...${NC}"
    bash scripts/import-cards.sh
}

cmd_llm_parse() {
    local limit="${1:-100}"
    echo -e "${GREEN}Running LLM parser on $limit cards...${NC}"
    source "$HOME/.cargo/env" 2>/dev/null || true
    cargo run --release -p mtg-import -- \
        --source data/AllPrintings.json \
        --db data/cards.db \
        --cache data/cards.bin \
        --llm-parse \
        --llm-limit "$limit"
}

cmd_test() {
    echo -e "${GREEN}Running all tests...${NC}"
    source "$HOME/.cargo/env" 2>/dev/null || true
    cargo test --all
}

cmd_logs() {
    local what="${1:-server}"
    if [ "$what" = "server" ]; then
        if [ -f /tmp/mtg-server.log ]; then
            tail -f /tmp/mtg-server.log
        else
            echo "No server logs found"
        fi
    elif [ "$what" = "web" ]; then
        if [ -f /tmp/mtg-web.log ]; then
            tail -f /tmp/mtg-web.log
        else
            echo "No web logs found"
        fi
    fi
}

cmd_help() {
    echo -e "${GREEN}MTG Arena — Server Management${NC}"
    echo "=============================="
    echo ""
    echo "Usage: ./scripts/server.sh <command> [args]"
    echo ""
    echo "Commands:"
    echo "  status              Show status of server and frontend"
    echo "  start [all|server|web]   Start server, frontend, or both (default: all)"
    echo "  stop  [all|server|web]   Stop server, frontend, or both (default: all)"
    echo "  restart [all|server|web] Restart server, frontend, or both"
    echo "  reload              Rebuild and restart the Rust server (keeps frontend)"
    echo "  build               Build all Rust crates and React frontend"
    echo "  import              Download and import card data from MTGJSON"
    echo "  llm-parse [limit]   Run LLM parser on unparsed cards (default: 100)"
    echo "  test                Run all Rust tests"
    echo "  logs [server|web]   Tail server or frontend logs"
    echo "  help                Show this help"
    echo ""
    echo "Examples:"
    echo "  ./scripts/server.sh start          # Start everything"
    echo "  ./scripts/server.sh reload          # Rebuild + restart server"
    echo "  ./scripts/server.sh stop server     # Stop only the Rust server"
    echo "  ./scripts/server.sh logs server     # Watch server logs"
    echo "  ./scripts/server.sh llm-parse 500   # Parse 500 cards with LLM"
    echo ""
}

# Main dispatch
case "${1:-help}" in
    status)   cmd_status ;;
    start)    cmd_start "${2:-all}" ;;
    stop)     cmd_stop "${2:-all}" ;;
    restart)  cmd_restart "${2:-all}" ;;
    reload)   cmd_reload ;;
    build)    cmd_build ;;
    import)   cmd_import ;;
    llm-parse) cmd_llm_parse "${2:-100}" ;;
    test)     cmd_test ;;
    logs)     cmd_logs "${2:-server}" ;;
    help|--help|-h) cmd_help ;;
    *)
        echo -e "${RED}Unknown command: $1${NC}"
        cmd_help
        exit 1
        ;;
esac
