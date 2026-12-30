<script lang="ts">
  import Button from "./Button.svelte";
  import Dropdown from "./Dropdown.svelte";
  import { onMount } from "svelte";
  import { invoke } from "../lib/tauri";
  import type { SettingsStore, SttKind, BackendMode } from "../lib/settings.svelte";

  let { store }: { store: SettingsStore } = $props();
  const STT_PER_MODE = [
    { value: "local", label: "Local" },
    { value: "cloud_fish_audio", label: "Fish Audio" },
    { value: "cloud_cohere", label: "Cohere" },
  ];
  const BOOST_OPTS = [
    { value: "off", label: "Off" },
    { value: "light", label: "Light" },
    { value: "normal", label: "Normal" },
    { value: "strong", label: "Strong" },
  ];
  const modesFallback: BackendMode[] = $derived(
    ["Message", "Mail", "Voice", "Agent"].map((m) => ({
      id: m.toLowerCase(),
      label: m,
      preset: "",
      prompt: "",
      stt: "local",
      llm: "",
      language: "",
      vocabulary: [],
      sounds_like: [],
      vocab_boost: "normal",
    })),
  );

  // Éditeur vocabulaire déplié par mode + brouillon CSV.
  let openVocab = $state<string | null>(null);
  let csvDraft = $state("");
  let vocabMsg = $state<string | null>(null);
  let vocabBusy = $state(false);

  // Modes par application.
  interface AppRule { app: string; mode: string; }
  let appRules = $state<AppRule[]>([]);
  let newApp = $state("");
  let newAppMode = $state("message");
  let focusedApp = $state<string | null>(null);
  let appMsg = $state<string | null>(null);

  const modeOpts = $derived((store.backendModes ?? []).map((m) => ({ value: m.id, label: m.label })));

  function refreshAppModes(): void {
    invoke<{ app_modes: AppRule[] }>("history_get_hex_prefs")
      .then((p) => { appRules = p?.app_modes ?? []; })
      .catch(() => {});
    invoke<string | null>("active_app").then((a) => { focusedApp = a; }).catch(() => {});
  }

  async function doBoost(m: BackendMode, v: string): Promise<void> {
    vocabMsg = null;
    try {
      const saved = await invoke<BackendMode>("vocab_set_boost", { id: m.id, boost: v });
      store.backendModes = (store.backendModes ?? []).map((x) => (x.id === saved.id ? { ...x, vocab_boost: saved.vocab_boost } : x));
      vocabMsg = `${m.label} : renfort ${v}.`;
    } catch (e) { vocabMsg = `Échec : ${String(e)}`; }
  }

  async function doImport(m: BackendMode): Promise<void> {
    if (!csvDraft.trim()) { vocabMsg = "Collez du CSV d'abord."; return; }
    vocabBusy = true; vocabMsg = null;
    try {
      const saved = await invoke<BackendMode>("vocab_import_csv", { id: m.id, csv: csvDraft });
      store.backendModes = (store.backendModes ?? []).map((x) =>
        x.id === saved.id ? { ...x, vocabulary: saved.vocabulary, sounds_like: saved.sounds_like } : x);
      vocabMsg = `${m.label} : ${saved.vocabulary?.length ?? 0} termes.`;
      csvDraft = "";
    } catch (e) { vocabMsg = `Échec : ${String(e)}`; }
    finally { vocabBusy = false; }
  }

  async function doExport(m: BackendMode): Promise<void> {
    vocabMsg = null;
    try {
      const csv = await invoke<string>("vocab_export_csv", { id: m.id });
      const blob = new Blob([csv ?? ""], { type: "text/csv" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url; a.download = `whisp-vocab-${m.id}.csv`; a.click();
      URL.revokeObjectURL(url);
      vocabMsg = "CSV téléchargé.";
    } catch (e) { vocabMsg = `Échec : ${String(e)}`; }
  }

  async function doAppSet(): Promise<void> {
    if (!newApp.trim()) { appMsg = "Nom d'app requis (ex. firefox)."; return; }
    try {
      const p = await invoke<{ app_modes: AppRule[] }>("app_mode_set", { app: newApp.trim(), mode: newAppMode });
      appRules = p.app_modes ?? [];
      appMsg = `« ${newApp.trim()} » → ${newAppMode}.`;
      newApp = "";
    } catch (e) { appMsg = `Échec : ${String(e)}`; }
  }

  async function doAppDelete(app: string): Promise<void> {
    try {
      const p = await invoke<{ app_modes: AppRule[] }>("app_mode_delete", { app });
      appRules = p.app_modes ?? [];
    } catch (e) { appMsg = `Échec : ${String(e)}`; }
  }

  onMount(refreshAppModes);
</script>

<section class="panel">
  <div class="card-head">
    <h1>Modes</h1>
    <p class="card-hint">Moteur voix-texte et vocabulaire par mode de dictée.</p>
  </div>
  <p class="muted">
    {store.hasKey === true || store.hasCohereKey === true ? "Clé cloud configurée — Fish Audio / Cohere disponibles." : "Sans clé cloud, Fish Audio et Cohere retombent en Local (ajoutez-les dans Agents & Voix)."}
  </p>
  <ul class="mode-list">
    {#each store.backendModes ?? modesFallback as m (m.id)}
      <li class="mode-row">
        <div class="mode-top">
          <label class="mode-pick">
            <input
              type="radio"
              name="whisp-mode-tab"
              checked={store.activeMode.toLowerCase() === m.id}
              onchange={() => store.chooseMode(m.label)}
            />
            <span>{m.label}</span>
          </label>
          <Dropdown
            options={STT_PER_MODE}
            value={m.stt === "cloud_fish_audio" ? "cloud_fish_audio" : m.stt === "cloud_cohere" ? "cloud_cohere" : "local"}
            label={`Voix-texte pour ${m.label}`}
            title={store.hasKey === true || store.hasCohereKey === true ? "Moteur de transcription" : "Ajoutez votre clé Fish ou Cohere dans Agents & Voix pour activer le cloud"}
            onselect={(v) => store.setModeStt(m, v as SttKind)}
          />
          <Button onclick={() => { openVocab = openVocab === m.id ? null : m.id; }}>
            {openVocab === m.id ? "Masquer" : `Vocabulaire (${m.vocabulary?.length ?? 0})`}
          </Button>
        </div>
        {#if openVocab === m.id}
          <div class="vocab-box">
            <div class="row">
              <span class="muted">Renfort</span>
              <Dropdown options={BOOST_OPTS} value={m.vocab_boost ?? "normal"} label="Renfort vocabulaire" onselect={(v) => doBoost(m, v)} />
              <Button onclick={() => doExport(m)}>Export CSV</Button>
            </div>
            {#if m.sounds_like && m.sounds_like.length > 0}
              <p class="field-hint">Sosies : {m.sounds_like.slice(0, 8).map((s) => `${s.wrong}→${s.right}`).join(", ")}{m.sounds_like.length > 8 ? "…" : ""}</p>
            {/if}
            <div class="row">
              <input
                value={csvDraft}
                oninput={(e) => { csvDraft = e.currentTarget.value; }}
                placeholder="terme,alias1|alias2 — un par import"
                aria-label="CSV vocabulaire"
                autocomplete="off"
                spellcheck={false}
              />
              <Button variant="primary" onclick={() => doImport(m)} disabled={vocabBusy} busy={vocabBusy}>
                {vocabBusy ? "Import…" : "Importer"}
              </Button>
            </div>
            {#if vocabMsg}<p class="field-hint" role="status">{vocabMsg}</p>{/if}
          </div>
        {/if}
      </li>
    {/each}
  </ul>

  <div class="field-label">
    <span>Modes par application{focusedApp ? ` — focus : ${focusedApp}` : ""}</span>
    <div class="row">
      <input
        value={newApp}
        oninput={(e) => { newApp = e.currentTarget.value; }}
        placeholder="firefox, code, org.gnome.Terminal…"
        aria-label="Application"
        autocomplete="off"
        spellcheck={false}
      />
      <Dropdown options={modeOpts} value={newAppMode} label="Mode" onselect={(v) => { newAppMode = v; }} />
      <Button variant="primary" onclick={doAppSet}>Ajouter</Button>
    </div>
    {#if appMsg}<p class="field-hint">{appMsg}</p>{/if}
    {#if appRules.length > 0}
      <ul class="rule-list">
        {#each appRules as r (r.app)}
          <li><span><strong>{r.app}</strong> → {r.mode}</span><Button onclick={() => doAppDelete(r.app)}>Retirer</Button></li>
        {/each}
      </ul>
    {/if}
  </div>
</section>

<style>
  .mode-row :global(.dropdown) {
    flex: 0 1 auto;
    margin-left: auto;
    max-width: 220px;
    min-width: 150px;
  }
  .mode-top {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
  }
  .mode-pick {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .vocab-box {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 8px;
    padding: 8px 0 4px 24px;
  }
  .rule-list {
    list-style: none;
    margin: 4px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .rule-list li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
</style>
