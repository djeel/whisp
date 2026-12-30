<script lang="ts">
  import Button from "./Button.svelte";
  import Dropdown from "./Dropdown.svelte";
  import { onMount } from "svelte";
  import { invoke } from "../lib/tauri";

  interface HistoryEntry {
    id: string;
    text_final: string;
    mode?: string;
    timestamp?: number;
  }

  function fmtTime(ts?: number): string {
    if (!ts) return "";
    const d = new Date(ts * 1000);
    return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
  }

  let { } = $props();
  let entries = $state<HistoryEntry[]>([]);
  let busy = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let retention = $state("week");
  let histBusy = $state(false);
  let query = $state("");
  let searching = $state(false);

  const RETENTION_OPTS = [
    { value: "off", label: "Off — rien garder" },
    { value: "day", label: "Jour — 1 jour" },
    { value: "week", label: "Semaine — 7 jours" },
    { value: "month", label: "Mois — 30 jours" },
    { value: "forever", label: "Toujours" },
  ];

  async function refresh(): Promise<void> {
    const q = query.trim();
    try {
      const list = q
        ? await invoke<HistoryEntry[]>("search_history", { query: q })
        : await invoke<HistoryEntry[]>("list_history", { limit: 10 });
      entries = list ?? [];
    } catch {
      entries = [];
    }
  }

  let searchTimer: number | null = null;
  function onSearchInput(v: string): void {
    query = v;
    searching = true;
    if (searchTimer !== null) clearTimeout(searchTimer);
    searchTimer = window.setTimeout(() => {
      searching = false;
      void refresh();
    }, 300);
  }

  async function repaste(id: string): Promise<void> {
    busy = id;
    notice = null;
    try {
      const msg = await invoke<string>("repaste", { id });
      notice = typeof msg === "string" ? msg : "Re-collé.";
    } catch (e) {
      notice = e instanceof Error ? e.message : "Re-collage impossible (backend en cours).";
    } finally {
      busy = null;
    }
  }

  async function undoPaste(): Promise<void> {
    busy = "undo";
    notice = null;
    try {
      const msg = await invoke<string>("undo_paste");
      notice = typeof msg === "string" ? msg : "Collage annulé.";
    } catch (e) {
      notice = e instanceof Error ? e.message : "Rien à annuler.";
    } finally {
      busy = null;
    }
  }

  async function doRetention(v: string): Promise<void> {
    retention = v; histBusy = true; notice = null;
    try {
      await invoke("history_set_retention", { retention: v });
      notice = "Rétention appliquée (élagage effectué).";
      await refresh();
    } catch (e) { notice = `Échec : ${String(e)}`; }
    finally { histBusy = false; }
  }

  async function doPrune(): Promise<void> {
    histBusy = true; notice = null;
    try {
      const n = await invoke<number>("history_prune");
      notice = `${n} entrée(s) élaguée(s).`;
      await refresh();
    } catch (e) { notice = `Échec : ${String(e)}`; }
    finally { histBusy = false; }
  }

  async function doClear(): Promise<void> {
    histBusy = true; notice = null;
    try {
      const n = await invoke<number>("history_clear");
      notice = `${n} entrée(s) vers la corbeille.`;
      await refresh();
    } catch (e) { notice = `Échec : ${String(e)}`; }
    finally { histBusy = false; }
  }

  onMount(() => {
    invoke<{ history_retention?: string }>("history_get_hex_prefs")
      .then((p) => { if (p?.history_retention) retention = p.history_retention; })
      .catch(() => {});
  });
  onMount(refresh);
</script>

<section class="panel">
  <div class="card-head">
    <h2>Historique récent</h2>
    <p class="card-hint">Re-collez une dictée au curseur, ou annulez le dernier collage.</p>
  </div>
  <div class="row">
    <input value={query} oninput={(e) => onSearchInput(e.currentTarget.value)} placeholder="Rechercher… (grep local déchiffré)" aria-label="Rechercher dans l'historique" autocomplete="off" spellcheck={false} />
    {#if searching}<span class="field-hint">…</span>{/if}
  </div>
  <div class="row">
    <Button onclick={undoPaste} disabled={busy === "undo"} busy={busy === "undo"}>Annuler le dernier collage</Button>
    <Dropdown options={RETENTION_OPTS} value={retention} label="Rétention" onselect={doRetention} />
    <Button onclick={doPrune} disabled={histBusy}>Élaguer</Button>
    <Button onclick={doClear} disabled={histBusy}>Tout corbeiller</Button>
  </div>
  {#if entries.length === 0}
    <p class="muted">Aucune dictée pour l'instant.</p>
  {:else}
    <ul class="recent">
      {#each entries as e (e.id)}
        <li>
          <span class="recent-text" title={e.text_final}>{e.text_final}</span>
          {#if e.timestamp}<span class="recent-time">{fmtTime(e.timestamp)}</span>{/if}
          <span class="recent-action"><Button onclick={() => repaste(e.id)} disabled={busy === e.id} busy={busy === e.id}>Re-coller</Button></span>
        </li>
      {/each}
    </ul>
  {/if}
  {#if notice}
    <p class="field-hint" role="status">{notice}</p>
  {/if}
</section>

<style>
  .recent {
    list-style: none;
    margin: 12px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .recent li {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .recent-text {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13px;
  }
  .recent-time {
    font-size: 11px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    flex-shrink: 0;
  }
  /* Hex list+detail : l'action apparaît au survol, le temps reste à droite. */
  .recent-action {
    margin-left: auto;
    opacity: 0;
    flex-shrink: 0;
  }
  .recent li:hover .recent-action,
  .recent li:focus-within .recent-action {
    opacity: 1;
  }
  @media (hover: none) {
    .recent-action { opacity: 1; }
  }
</style>
