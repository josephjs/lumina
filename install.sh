#!/usr/bin/env bash
set -euo pipefail

APP_ID="org.lumina.Presenter"
PREFIX="${HOME}/.local"

echo "Building Lumina Presenter (release)..."
cargo build --release

echo "Installing binary to ${PREFIX}/bin/lumina..."
install -Dm755 target/release/lumina "${PREFIX}/bin/lumina"

echo "Installing desktop entry, icon, and AppStream metainfo..."
install -Dm644 "resources/${APP_ID}.desktop" "${PREFIX}/share/applications/${APP_ID}.desktop"
install -Dm644 "resources/${APP_ID}.svg" "${PREFIX}/share/icons/hicolor/scalable/apps/${APP_ID}.svg"
install -Dm644 "resources/${APP_ID}.metainfo.xml" "${PREFIX}/share/metainfo/${APP_ID}.metainfo.xml"

# Refresh desktop, icon, and AppStream caches so COSMIC Store picks it up immediately
update-desktop-database "${PREFIX}/share/applications" 2>/dev/null || true
gtk-update-icon-cache -f -t "${PREFIX}/share/icons/hicolor" 2>/dev/null || true
appstreamcli refresh-cache --force 2>/dev/null || true

echo "Done! Lumina Presenter is now registered with COSMIC."
