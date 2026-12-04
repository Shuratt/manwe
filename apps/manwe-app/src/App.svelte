<script>
  let status = $state("Pronto (100% Locale & Offline — Apache 2.0 / MIT)");
</script>

<main class="min-h-screen flex flex-col items-center justify-center p-6 text-center">
  <div class="max-w-lg w-full rounded-2xl border border-zinc-800 bg-zinc-900/70 p-8 shadow-xl">
    <h1 class="text-3xl font-semibold tracking-tight text-white">Manwe</h1>
    <p class="mt-2 text-sm text-zinc-400">
      Trasforma ebook e documenti in audiolibri navigabili per capitoli, 100% offline.
    </p>
    <div class="mt-6 rounded-xl bg-zinc-950/80 border border-zinc-800 px-4 py-3 text-xs text-emerald-400 font-mono">
      {status}
    </div>
  </div>
</main>
