<!-- TrendChart menerima titik berlabel dan pembanding opsional per titik; formatValue mengatur nilai. -->
<script module lang="ts">
  export interface TrendPoint { label: string; value: number; comparison?: number | null }
  export interface TrendChartProps { points: TrendPoint[]; formatValue?: (value: number) => string; label?: string; comparisonLabel?: string }
</script>
<script lang="ts">
  import { formatQty } from "$lib/utils/format";
  let { points, formatValue = formatQty, label = "Tren", comparisonLabel = "Periode sebelumnya" }: TrendChartProps = $props();
  let active = $state<number | null>(null);
  let data = $derived(points.filter(p=>Number.isFinite(p.value)));
  let max = $derived(Math.max(1,...data.flatMap(p=>[p.value,Number.isFinite(p.comparison) ? p.comparison! : 0])));
  let min = $derived(Math.min(0,...data.flatMap(p=>[p.value,Number.isFinite(p.comparison) ? p.comparison! : 0])));
  const x = (i:number, n:number) => n === 1 ? 300 : 20 + i*560/(n-1);
  const y = (v:number, lo:number, hi:number) => 170 - (v-lo)/(hi-lo)*150;
  let line = $derived(data.map((p,i)=>`${x(i,data.length)},${y(p.value,min,max)}`).join(" "));
  let comparisonPaths = $derived.by(() => { const groups:string[][] = []; let group:string[] = []; data.forEach((p,i)=>{ if(p.comparison != null && Number.isFinite(p.comparison)) group.push(`${x(i,data.length)},${y(p.comparison,min,max)}`); else if(group.length){groups.push(group);group=[];} }); if(group.length) groups.push(group); return groups.map(g=>g.join(" ")); });
</script>
{#if data.length}
<div class="plot"><svg viewBox="0 0 600 190" preserveAspectRatio="none" role="img" aria-label={label}>
  {#each [20,70,120,170] as tick}<line x1="20" x2="580" y1={tick} y2={tick} class="grid"/>{/each}
  {#if data.length > 1}<polygon points={`20,170 ${line} 580,170`} class="area"/>{/if}
  {#each comparisonPaths as path}<polyline points={path} class="comparison"/>{/each}
  <polyline points={line} class="line"/>
  {#if active !== null && data[active]}<line x1={x(active,data.length)} x2={x(active,data.length)} y1="20" y2="170" class="crosshair"/><circle cx={x(active,data.length)} cy={y(data[active].value,min,max)} r="4" class="dot"/>{/if}
  {#each data as point, i}<rect role="presentation" x={x(i,data.length) - (data.length === 1 ? 280 : 280/Math.max(1,data.length-1))} y="0" width={data.length === 1 ? 560 : 560/Math.max(1,data.length-1)} height="190" fill="transparent" onpointerenter={() => active=i} onpointerleave={() => active=null}/>{/each}
</svg><div class="end-labels"><span>{data[0].label}</span><span>{data.length > 1 ? data[data.length-1].label : ""}</span></div></div>
<div class="point-list" aria-label="Titik data">{#each data as point, i}<button type="button" onfocus={() => active=i} onblur={() => active=null} onpointerenter={() => active=i} onpointerleave={() => active=null} aria-label={`${point.label}: ${formatValue(point.value)}${point.comparison != null ? `; ${comparisonLabel}: ${formatValue(point.comparison)}` : ""}`}><span class="sr-only">{point.label}</span></button>{/each}</div>
<p class="readout" aria-live="polite">{#if active !== null && data[active]}<strong>{data[active].label}</strong> · {formatValue(data[active].value)}{#if data[active].comparison != null} · {comparisonLabel}: {formatValue(data[active].comparison!)}{/if}{:else}Arahkan penunjuk atau fokus ke titik untuk melihat nilai.{/if}</p>
<details><summary>Lihat tabel data</summary><div class="scroll"><table><thead><tr><th>Periode</th><th>Nilai</th>{#if data.some(p=>p.comparison != null)}<th>{comparisonLabel}</th>{/if}</tr></thead><tbody>{#each data as point}<tr><td>{point.label}</td><td>{formatValue(point.value)}</td>{#if data.some(p=>p.comparison != null)}<td>{point.comparison != null ? formatValue(point.comparison) : "–"}</td>{/if}</tr>{/each}</tbody></table></div></details>
{:else}<p class="empty">Belum ada data.</p>{/if}
<style>
.plot svg{display:block;width:100%;height:200px;overflow:visible}.grid{stroke:var(--chart-grid);stroke-width:1;vector-effect:non-scaling-stroke}.area{fill:var(--chart-area)}.line,.comparison{fill:none;stroke:var(--chart-1);stroke-width:2;vector-effect:non-scaling-stroke}.comparison{stroke:var(--chart-muted);stroke-dasharray:5 4}.crosshair{stroke:var(--chart-muted);stroke-width:1;vector-effect:non-scaling-stroke}.dot{fill:var(--chart-1);stroke:var(--tactile-card);stroke-width:2;vector-effect:non-scaling-stroke}.end-labels{display:flex;justify-content:space-between;color:var(--text-muted);font-size:var(--text-xs);gap:8px}.point-list{display:flex;height:1px;overflow:visible}.point-list button{flex:1 1 0;min-width:0;padding:0;border:0;height:1px;opacity:0}.point-list button:focus-visible{opacity:1;height:4px;outline:2px solid var(--focus-ring)}.readout{min-height:1.5em;font-size:var(--text-sm);color:var(--text-secondary);margin:10px 0 0}details{margin-top:12px;font-size:var(--text-sm);color:var(--text-secondary)}summary{cursor:pointer}summary:focus-visible{outline:2px solid var(--focus-ring)}.scroll{overflow:auto}table{width:100%;border-collapse:collapse;margin-top:8px;text-align:left}th,td{padding:6px;border-bottom:1px solid var(--border)}td:not(:first-child),th:not(:first-child){text-align:right}.empty{color:var(--text-muted);font-size:var(--text-sm)}
</style>
