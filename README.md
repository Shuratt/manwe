# Manwe

**Manwe** è un'applicazione desktop per macOS (progettata con architettura cross-platform pronta per il futuro porting su Android) che trasforma ebook e documenti in audiolibri navigabili per capitoli.

---

## Principi Fondamentali

- **100% Locale e Offline:** nessuna chiamata a servizi cloud o API proprietarie (niente Gemini, OpenAI, ElevenLabs, Google Cloud, ecc.). Dopo l'eventuale download iniziale dei pesi open-source da Hugging Face, l'app funziona interamente offline.
- **Solo Licenze Permissive (Apache 2.0 / MIT):** tutti i runtime e i modelli AI integrati usano esclusivamente licenze permissive (`Apache 2.0` o `MIT`). Sono esclusi modelli non commerciali (`CC-BY-NC`, `CPML`) e componenti `GPL`/`AGPL` (es. `poppler`, `espeak-ng`, build GPL di `ffmpeg`).
- **Architettura Cross-Platform (`Tauri v2` + `Rust`):**
  - [`crates/manwe-core`](crates/manwe-core): core pure-Rust agnostico rispetto alla piattaforma (ingestion documenti, inferenza LLM locale via `llama.cpp`, TTS locale via `ONNX Runtime`, packaging `.m4b`, gestione modelli).
  - [`apps/manwe-app`](apps/manwe-app): shell Tauri v2 + Svelte 5 + Tailwind CSS con UI single-window reattiva.
  - Per le regole complete di portabilità e vincoli di progetto consulta [`AGENTS.md`](AGENTS.md).

---

## Stack AI & Formati Supportati

| Componente | Tecnologia / Modello | Licenza |
| :--- | :--- | :--- |
| **Formati Input** | `.epub`, `.pdf`, `.md`, `.docx`, `.doc` (fallback testo), `.txt` | Pure-Rust (MIT / Apache 2.0) |
| **Small LLM (Normalizzazione & Chaptering)** | `Qwen2.5-1.5B-Instruct` (`Q4_K_M` `.gguf`, sostituibile con `.gguf` locale) su `llama.cpp` | **Apache 2.0** (pesi) / **MIT** (runtime) |
| **TTS Multilingua (IT/EN)** | `Kokoro-82M` (`.onnx`) su `ONNX Runtime` dietro trait `LocalTtsEngine` | **Apache 2.0** (codice e pesi) / **MIT** (runtime) |
| **Export Audiolibro** | `.m4b` (AAC `vo-aacenc` + atomi capitoli `chpl` pure-Rust) | **Apache 2.0** / **MIT** |

---

## Setup Automatico (Consigliato — macOS)

Lo script unico [`scripts/setup.sh`](scripts/setup.sh) verifica e installa automaticamente tutte le dipendenze (`cmake`, `node`, `rustup` + toolchain `stable`, pacchetti `npm`), esegue i test Rust/frontend e avvia l'applicazione al termine:

```bash
git clone git@github.com:Shuratt/manwe.git
cd manwe
./scripts/setup.sh
```

Per eseguire il setup completo e le verifiche senza avviare la finestra Tauri (utile in CI o terminal-only):

```bash
./scripts/setup.sh --no-launch
```

---

## Requisiti di Setup Manuale (macOS)

1. **Xcode Command Line Tools:**
   ```bash
   xcode-select --install
   ```
2. **Rust Toolchain (`rustup`) e `cmake`:**
   ```bash
   brew install rustup cmake
   rustup default stable
   ```
   Assicurati che `rustc` e `cargo` siano nel `PATH` (con Homebrew `rustup` keg-only: `export PATH="/opt/homebrew/opt/rustup/bin:$PATH"`).
3. **Node.js (>= 20) e npm:**
   ```bash
   node --version
   npm --version
   ```

---

## Installazione, Sviluppo e Test

Clona il repository e installa le dipendenze frontend:

```bash
git clone git@github.com:Shuratt/manwe.git
cd manwe
npm --prefix apps/manwe-app install
```

### Esecuzione dei Test

- **Test Rust (workspace completo):**
  ```bash
  cargo test --workspace
  ```
- **Test Frontend (`vitest`) e build UI:**
  ```bash
  npm --prefix apps/manwe-app test
  npm --prefix apps/manwe-app run build
  ```

### Avvio in Sviluppo (Tauri v2)

```bash
npm --prefix apps/manwe-app run tauri dev
```

### Build Desktop

```bash
npm --prefix apps/manwe-app run tauri build
```

---

## Utilizzo dell'App

1. **Configurazione Modelli (primo avvio o offline):**
   - Apri il **Gestore Modelli** per scaricare da Hugging Face i pesi `Qwen2.5-1.5B-Instruct` (`.gguf`) e `Kokoro-82M` (`.onnx`) con verifica automatica `SHA256`, oppure seleziona file già presenti sul tuo disco per lavorare senza connessione.
2. **Importazione Documento:**
   - Trascina un file (`.epub`, `.pdf`, `.md`, `.docx`, `.doc`, `.txt`) nella finestra principale e scegli lingua (`IT` / `EN` / `Auto`) e voce locale.
3. **Revisione Capitoli & Pre-ascolto:**
   - Ispeziona la lista dei capitoli rilevati (con anteprima del testo normalizzato) e attiva lo **skip** per sezioni non narrative (es. copyright, indice, bibliografia).
   - Avvia la sintesi: il primo capitolo è riproducibile subito nel player integrato (`0.8x`–`2.0x`) mentre i capitoli successivi vengono generati in coda in background.
4. **Esportazione `.m4b`:**
   - Esporta l'audiolibro completo in formato `.m4b` con capitoli navigabili compatibile con Apple Books, VLC e player audiolibri standard.

---

## Stato Avanzamento (Milestone)

- [x] **Milestone 1:** Setup repository, `.gitignore`, `AGENTS.md`, workspace Rust (`manwe-core`) e scheletro Tauri v2 + Svelte 5 + Tailwind (`manwe-app`).
- [ ] **Milestone 2:** Parser multi-formato + inferenza `llama.cpp` (`Qwen2.5` Apache 2.0) per normalizzazione e `Content-Aware Chaptering`.
- [ ] **Milestone 3:** TTS locale `Kokoro-82M` su `ONNX Runtime` + fonemizzatore pure-Rust + muxer `.m4b`.
- [ ] **Milestone 4:** UI completa, player navigabile per capitoli e Gestore Modelli offline.
