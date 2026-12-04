#!/usr/bin/env bash
set -euo pipefail

# Manwe — Script di setup completo e automatizzato (macOS)
# Uso:
#   ./scripts/setup.sh             # Installa dipendenze, verifica build/test e avvia l'app
#   ./scripts/setup.sh --no-launch # Installa dipendenze e verifica build/test senza avviare la GUI

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP_DIR="${ROOT_DIR}/apps/manwe-app"
LAUNCH_APP=true

for arg in "$@"; do
  case "$arg" in
    --no-launch)
      LAUNCH_APP=false
      ;;
    -h|--help)
      echo "Uso: $0 [--no-launch]"
      echo "  --no-launch   Esegue setup, build e test senza avviare Tauri dev"
      exit 0
      ;;
    *)
      echo "Opzione non riconosciuta: $arg" >&2
      exit 1
      ;;
  esac
done

log() {
  printf "\n\033[1;34m[manwe-setup]\033[0m %s\n" "$1"
}

warn() {
  printf "\033[1;33m[attenzione]\033[0m %s\n" "$1"
}

err() {
  printf "\033[1;31m[errore]\033[0m %s\n" "$1" >&2
}

if [[ "$(uname -s)" != "Darwin" ]]; then
  err "Questo script di setup è pensato per macOS."
  exit 1
fi

# 1. Xcode Command Line Tools
log "Verifica Xcode Command Line Tools..."
if ! xcode-select -p >/dev/null 2>&1; then
  warn "Xcode Command Line Tools non trovati. Avvio installazione..."
  xcode-select --install || true
  err "Completa l'installazione di Xcode Command Line Tools dalla finestra di sistema e riesegui questo script."
  exit 1
fi

# 2. Homebrew
log "Verifica Homebrew..."
if ! command -v brew >/dev/null 2>&1; then
  err "Homebrew non trovato. Installalo da https://brew.sh e riesegui questo script."
  exit 1
fi

BREW_PREFIX="$(brew --prefix)"
export PATH="${BREW_PREFIX}/bin:${BREW_PREFIX}/opt/rustup/bin:${HOME}/.cargo/bin:${PATH}"

# 3. Dipendenze di sistema (cmake, node, rustup)
log "Verifica/installazione dipendenze Homebrew (cmake, node, rustup)..."
PACKAGES_TO_INSTALL=()
command -v cmake >/dev/null 2>&1 || PACKAGES_TO_INSTALL+=("cmake")
command -v node >/dev/null 2>&1 || PACKAGES_TO_INSTALL+=("node")
if ! command -v rustup >/dev/null 2>&1; then
  PACKAGES_TO_INSTALL+=("rustup")
fi

if [[ ${#PACKAGES_TO_INSTALL[@]} -gt 0 ]]; then
  log "Installazione pacchetti mancanti: ${PACKAGES_TO_INSTALL[*]}"
  brew install "${PACKAGES_TO_INSTALL[@]}"
fi

# 4. Configurazione toolchain Rust
log "Verifica toolchain Rust..."
if ! rustup toolchain list | grep -q "default)"; then
  log "Installazione toolchain Rust stable..."
  rustup default stable
fi

if ! grep -q 'opt/rustup/bin' "${HOME}/.zshrc" 2>/dev/null; then
  if [[ -d "${BREW_PREFIX}/opt/rustup/bin" ]]; then
    if [[ -w "${HOME}/.zshrc" ]] || [[ ! -e "${HOME}/.zshrc" && -w "${HOME}" ]]; then
      log "Aggiunta di ${BREW_PREFIX}/opt/rustup/bin al PATH in ~/.zshrc..."
      printf '\n# Manwe: Rustup Homebrew PATH\nexport PATH="%s/opt/rustup/bin:$PATH"\n' "${BREW_PREFIX}" >> "${HOME}/.zshrc"
    else
      warn "Impossibile scrivere ~/.zshrc: aggiungi manualmente 'export PATH=\"${BREW_PREFIX}/opt/rustup/bin:\$PATH\"' al tuo shell profile."
    fi
  fi
fi

rustc --version
cargo --version
cmake --version
node --version
npm --version

# 5. Dipendenze Frontend (Tauri v2 + Svelte 5 + Tailwind)
log "Installazione dipendenze npm in apps/manwe-app..."
npm --prefix "${APP_DIR}" install --no-audit --no-fund

# 6. Verifica Build & Test automatici
log "Esecuzione test frontend (vitest) e build UI..."
npm --prefix "${APP_DIR}" test
npm --prefix "${APP_DIR}" run build

log "Esecuzione test Rust workspace (manwe-core + manwe-app)..."
cargo test --manifest-path "${ROOT_DIR}/Cargo.toml" --workspace

# 7. Primo avvio applicazione
if [[ "${LAUNCH_APP}" == "true" ]]; then
  log "Setup completato! Avvio di Manwe (Tauri v2)..."
  exec npm --prefix "${APP_DIR}" run tauri dev
else
  log "Setup e verifiche completati con successo (--no-launch attivo)."
fi
