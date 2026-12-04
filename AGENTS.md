# AGENTS.md — Regole Architetturali e Vincoli di Progetto per Manwe

Questo documento definisce l'architettura, le regole di portabilità cross-platform (macOS -> Android) e i vincoli tassativi di licenza e funzionamento offline per **Manwe**. Ogni agente o sviluppatore che lavora su questo repository **DEVE** rispettarli senza eccezioni.

---

## 1. Vincoli Tassativi (Non Negoziabili)

1. **100% Locale & Offline:**
   - L'applicazione deve funzionare interamente in locale e offline (dopo l'eventuale download iniziale dei pesi open-source da parte dell'utente).
   - **VIETATO** integrare o chiamare SDK/API cloud o proprietarie: Gemini API, Google Cloud, OpenAI, Anthropic, ElevenLabs, Azure Speech, AWS Polly o qualsiasi altro servizio remoto.
2. **Solo Licenze Permissive (Apache 2.0 / MIT):**
   - Tutti i modelli AI (Small LLM per testo/chaptering e TTS per voce) devono essere **open-weights** con licenza **esclusivamente Apache 2.0 o MIT** su codice e pesi.
   - **VIETATO** integrare modelli o runtime con licenze **CC-BY-NC**, **CPML** (es. XTTS-v2), **GPL** / **AGPL** (es. `poppler`, `espeak-ng`, build GPL di `ffmpeg`) o licenze non commerciali/restrittive che ostacolino la distribuzione su macOS o Android.
   - Le crate Rust ausiliarie devono avere licenze permissive compatibili (MIT, Apache-2.0, BSD-2/3-Clause, ISC, Zlib, Unlicense).
3. **Zero Python e Zero API Apple-Only nel Core:**
   - Nessuna dipendenza da Python, `PyTorch`, `MLX`, `AVSpeechSynthesizer`, `AudioToolbox`, `CoreFoundation` o altre API esclusive Apple dentro `crates/manwe-core`.

---

## 2. Architettura Cross-Platform (macOS ora -> Android dopo)

Il repository è strutturato come workspace Cargo + app Tauri v2 per condividere il 100% del core e della UI tra desktop macOS e futuro target mobile Android:

- **`crates/manwe-core/`** *(Crate Rust puro, agnostico rispetto alla piattaforma)*:
  - `ingestion`: estrazione testo e metadati strutturali (`.epub`, `.pdf`, `.md`, `.docx`, `.doc`, `.txt`) con librerie pure-Rust permissive.
  - `llm`: inferenza locale via `llama.cpp` (MIT), finestre scorrevoli a basso consumo RAM per normalizzazione prosodica e `Content-Aware Chaptering`.
  - `tts`: trait asincrono `LocalTtsEngine` + backend `Kokoro-82M` su `ONNX Runtime` (MIT / Apache 2.0) + fonemizzatore G2P pure-Rust (MIT/Apache 2.0, zero `espeak-ng`).
  - `audio`: segmentazione frasi/pause, encoder AAC permissivo (`vo-aacenc`, Apache 2.0) e muxer ISO-BMFF (`.m4b`) pure-Rust con atomi capitoli (`chpl`).
  - `models`: catalogo modelli Apache 2.0/MIT, download opzionale da Hugging Face con verifica `SHA256` e supporto file già presenti su disco offline.
  - `pipeline`: orchestrazione asincrona con `CancellationToken` ed eventi di progresso.
- **`apps/manwe-app/`** *(Shell Tauri v2 + Svelte 5 + Tailwind CSS)*:
  - UI single-window reattiva (layout desktop che scala su schermo mobile Android).
  - Player integrato per capitoli, lista capitoli interattiva con toggle skip, Gestore Modelli offline, esportazione `.m4b`.
  - Nessuna operazione bloccante sul thread UI: estrazione, LLM, TTS e muxing girano su worker thread asincroni.

### Regole di Portabilità Android in `manwe-core`
- Usare `#[cfg(target_os = "macos")]` e `#[cfg(target_os = "android")]` **solo** per selezionare il backend di accelerazione hardware (`metal` vs `vulkan`/NEON per `llama.cpp`; `CoreML`/`CPU` vs `NNAPI`/`CPU` per `ONNX Runtime`).
- Non hardcodare mai path di sistema (`/Users/...`, `/tmp/...`); ricevere sempre le directory dati/cache/modelli dall'esterno tramite configurazione (`AppPaths` risolti da Tauri `app.path()`).
- Non invocare binari esterni tramite `std::process::Command` per parsing, TTS o muxing audio.

---

## 3. Modelli Predefiniti

| Ruolo | Modello Predefinito | Formato | Runtime | Licenza |
| :--- | :--- | :--- | :--- | :--- |
| Small LLM (Normalizzazione & Chaptering) | `Qwen2.5-1.5B-Instruct` (`Q4_K_M`) *(opz. 3B o custom `.gguf`)* | `.gguf` | `llama.cpp` (MIT) | **Apache 2.0** |
| TTS Multilingua (IT/EN) | `Kokoro-82M` | `.onnx` | `ONNX Runtime` (MIT) | **Apache 2.0** (codice e pesi) |
