<!-- Gunakan ChartCard untuk membungkus grafik; isi children dan opsional actions/table sebagai snippet. -->
<script module lang="ts">
  import type { Snippet } from "svelte";
  export interface ChartCardProps { title: string; subtitle?: string; children: Snippet; actions?: Snippet; table?: Snippet }
</script>
<script lang="ts">
  let { title, subtitle, children, actions, table }: ChartCardProps = $props();
  let showTable = $state(false);
</script>
<section class="chart-card" aria-label={title}>
  <header><div><h2>{title}</h2>{#if subtitle}<p>{subtitle}</p>{/if}</div><div class="actions">{#if actions}{@render actions()}{/if}{#if table}<button type="button" class="toggle" onclick={() => showTable = !showTable} aria-pressed={showTable}>{showTable ? "Lihat grafik" : "Lihat tabel"}</button>{/if}</div></header>
  {#if showTable && table}{@render table()}{:else}{@render children()}{/if}
</section>
<style>
  .chart-card{min-width:0;padding:var(--space-5);background:var(--tactile-card);border-radius:var(--radius-md);box-shadow:var(--shadow-card)}
  header{display:flex;justify-content:space-between;align-items:start;gap:var(--space-3);flex-wrap:wrap;margin-bottom:var(--space-4)} h2{font-size:var(--text-base);font-weight:650;margin:0} p{font-size:var(--text-sm);color:var(--text-secondary);margin:4px 0 0}.actions{display:flex;gap:8px;align-items:center;flex-wrap:wrap}.toggle{font:inherit;font-size:var(--text-xs);color:var(--text-secondary);background:var(--tactile-raised);border:0;box-shadow:var(--shadow-button);border-radius:var(--radius-sm);padding:7px 10px;cursor:pointer}.toggle:focus-visible{outline:2px solid var(--focus-ring);outline-offset:2px}
</style>
