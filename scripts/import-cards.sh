#!/usr/bin/env bash
# scripts/import-cards.sh — Download MTGJSON data and import into the card database.
set -euo pipefail

DATA_DIR="data"
mkdir -p "$DATA_DIR"

# Download AllPrintings.json if not present
if [ ! -f "$DATA_DIR/AllPrintings.json" ]; then
    echo "Downloading AllPrintings.json from MTGJSON..."
    curl -L -o "$DATA_DIR/AllPrintings.json.zip" \
        "https://mtgjson.com/api/v5/AllPrintings.json.zip"
    unzip -o "$DATA_DIR/AllPrintings.json.zip" -d "$DATA_DIR"
    rm "$DATA_DIR/AllPrintings.json.zip"
    echo "Download complete."
else
    echo "AllPrintings.json already exists, skipping download."
fi

echo ""
echo "Importing cards..."
cargo run --release -p mtg-import -- \
    --source "$DATA_DIR/AllPrintings.json" \
    --db "$DATA_DIR/cards.db" \
    --cache "$DATA_DIR/cards.bin"

echo ""
echo "Import complete. Files:"
ls -lh "$DATA_DIR/cards.db" "$DATA_DIR/cards.bin"
