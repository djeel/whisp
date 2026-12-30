<script lang="ts">
  import Button from "./Button.svelte";
  import { invoke } from "../lib/tauri";
  import type { SettingsStore } from "../lib/settings.svelte";

  let { store }: { store: SettingsStore } = $props();


  // Fichier → texte.
  let filePath = $state("");
  let fileDone = $state<string | null>(null);
  let fileMsg = $state<string | null>(null);
  let fileBusy = $state(false);


  // Annotations.
  let annotateNotes = $state("");
  let annotateDone = $state<string | null>(null);
  let annotateBusy = $state(false);

  const modeId = $derived(store.activeMode?.toLowerCase?.() ?? "message");
  async function doTranscribe(): Promise<void> {
    if (!filePath.trim()) { fileMsg = "Indiquez un chemin audio."; return; }
    fileBusy = true; fileMsg = null; fileDone = null;
    try {
      fileDone = await invoke<string>("transcribe_file", { path: filePath.trim(), mode: modeId, language: null });
      fileMsg = "Transcription collée ci-dessous.";
    } catch (e) { fileMsg = `Échec : ${String(e)}`; }
    finally { fileBusy = false; }
  }

  async function doAnnotate(): Promise<void> {
    annotateBusy = true; annotateDone = null;
    try {
      const r = await invoke<{ dir: string }>("annotate", { notes: annotateNotes || null });
      annotateDone = r.dir;
      annotateNotes = "";
    } catch (e) { annotateDone = `Échec : ${String(e)}`; }
    finally { annotateBusy = false; }
  }
</script>

<section class="panel">
  <div class="card-head">
    <h1>Studio</h1>
    <p class="card-hint">Fichiers et annotations — mode actif : {store.activeMode}.</p>
  </div>

  <div class="field-label">
    <span>Transcrire un fichier</span>
    <div class="row">
      <input value={filePath} oninput={(e) => { filePath = e.currentTarget.value; }} placeholder="/chemin/audio.mp3 (wav natif, autres via ffmpeg)" aria-label="Fichier audio" autocomplete="off" spellcheck={false} />
      <Button variant="primary" onclick={doTranscribe} disabled={fileBusy} busy={fileBusy}>{fileBusy ? "Transcription…" : "Transcrire"}</Button>
    </div>
    {#if fileMsg}<p class="field-hint">{fileMsg}</p>{/if}
    {#if fileDone}<p class="result">{fileDone}</p>{/if}
  </div>



  <div class="field-label">
    <span>Annoter l'écran</span>
    <div class="row">
      <input value={annotateNotes} oninput={(e) => { annotateNotes = e.currentTarget.value; }} placeholder="Notes à joindre à la capture…" aria-label="Notes annotation" autocomplete="off" spellcheck={false} />
      <Button variant="primary" onclick={doAnnotate} disabled={annotateBusy} busy={annotateBusy}>{annotateBusy ? "Capture…" : "Capturer"}</Button>
    </div>
    {#if annotateDone}<p class="field-hint">{annotateDone}</p>{/if}
  </div>
</section>

<style>
  .result {
    white-space: pre-wrap;
    background: var(--surface, rgba(127, 127, 127, 0.08));
    border-radius: 8px;
    padding: 8px 10px;
  }
</style>
