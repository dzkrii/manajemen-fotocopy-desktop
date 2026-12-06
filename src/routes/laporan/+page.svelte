<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "$lib/api";
  import type { DailyReport } from "$lib/types";
  import {
    extractErrorMessage,
    formatDateLong,
    formatQty,
    formatRupiah,
    offsetLocalISO,
    paymentMethodLabel,
    todayLocalISO,
  } from "$lib/utils/format";
  import Icon from "$lib/components/Icon.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import ErrorBanner from "$lib/components/ErrorBanner.svelte";

  let selectedDate = $state(todayLocalISO());
  let report = $state<DailyReport | null>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);

  const averagePerTransaction = $derived.by(() => {
    if (!report || report.transactionCount <= 0) return 0;
    return Math.round(report.revenue / report.transactionCount);
  });

  async function loadReport() {
    if (!selectedDate) return;
    loading = true;
    error = null;
    try {
      report = await api.reportDaily(selectedDate);
    } catch (err) {
      error = extractErrorMessage(err);
    } finally {
      loading = false;
    }
  }

  function pickDate(dateYmd: string) {
    selectedDate = dateYmd;
    loadReport();
  }

  onMount(() => {
    loadReport();
  });
</script>

<div class="page-shell">
  <header class="page-header">
    <div>
      <h1 class="page-title">Laporan Harian</h1>
      <p class="page-subtitle">
        Ringkasan omzet, metode pembayaran, layanan terlaris, dan stok menipis
      </p>
    </div>

    <div class="date-controls">
      <button
        type="button"
        class="btn btn-secondary btn-sm"
        onclick={() => pickDate(offsetLocalISO(-1))}
      >
        Kemarin
      </button>
      <button
        type="button"
        class="btn btn-secondary btn-sm"
        onclick={() => pickDate(todayLocalISO())}
      >
        Hari Ini
      </button>
      <input
        type="date"
        class="input date-input"
        aria-label="Pilih tanggal laporan"
        bind:value={selectedDate}
        onchange={loadReport}
      />
      <button
        type="button"
        class="btn btn-secondary btn-sm"
        onclick={loadReport}
        disabled={loading}
      >
        <Icon name="refresh" size={14} />
        Muat Ulang
      </button>
    </div>
  </header>

  {#if error}
    <ErrorBanner message={error} onretry={loadReport} />
  {:else if loading}
    <div class="card state-box">Memuat laporan harian...</div>
  {:else if report}
    <div class="date-banner">
      Menampilkan laporan untuk <strong>{formatDateLong(report.date)}</strong> (transaksi batal tidak dihitung)
    </div>

    <!-- KPI Cards -->
    <section class="kpi-grid" aria-label="Ringkasan harian">
      <div class="card kpi-card">
        <div class="kpi-label">Total Omzet</div>
        <div class="kpi-value tabular">{formatRupiah(report.revenue)}</div>
      </div>

      <div class="card kpi-card">
        <div class="kpi-label">Transaksi Selesai</div>
        <div class="kpi-value tabular">{formatQty(report.transactionCount, 0)}</div>
      </div>

      <div class="card kpi-card">
        <div class="kpi-label">Rata-rata / Transaksi</div>
        <div class="kpi-value tabular">{formatRupiah(averagePerTransaction)}</div>
      </div>

      <div class={["card kpi-card", report.lowStock.length > 0 && "kpi-warn"]}>
        <div class="kpi-label">Item Stok Menipis</div>
        <div class="kpi-value tabular">{formatQty(report.lowStock.length, 0)}</div>
      </div>
    </section>

    <div class="report-grid">
      <!-- Per Metode Pembayaran -->
      <section class="card panel">
        <h2 class="panel-title">Per Metode Pembayaran</h2>
        {#if report.byPaymentMethod.length === 0}
          <p class="muted-note">Belum ada data metode pembayaran.</p>
        {:else}
          <div class="method-list">
            {#each report.byPaymentMethod as pm (pm.method)}
              {@const pct = report.revenue > 0 ? Math.min(100, Math.round((pm.total / report.revenue) * 100)) : 0}
              <div class="method-row">
                <div class="method-top">
                  <span class="method-name">{paymentMethodLabel(pm.method)}</span>
                  <span class="method-stats tabular">
                    {pm.count} trx • <strong>{formatRupiah(pm.total)}</strong> ({pct}%)
                  </span>
                </div>
                <div class="bar-track" aria-hidden="true">
                  <div class="bar-fill" style:width={`${pct}%`}></div>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </section>

      <!-- Stok Menipis -->
      <section class="card panel">
        <div class="panel-head">
          <h2 class="panel-title">Stok Menipis Saat Ini</h2>
          <a href="/stok" class="btn btn-secondary btn-sm">Kelola Stok</a>
        </div>
        {#if report.lowStock.length === 0}
          <p class="ok-note">Semua stok bahan berada di atas batas minimum.</p>
        {:else}
          <ul class="low-list">
            {#each report.lowStock as stk (stk.id)}
              <li class="low-item">
                <span class="low-name wrap-anywhere">{stk.name}</span>
                <span class="badge badge-warning tabular">
                  Sisa {formatQty(stk.qty)} / min {formatQty(stk.minQty)} {stk.unit}
                </span>
              </li>
            {/each}
          </ul>
        {/if}
      </section>
    </div>

    <!-- Per Layanan -->
    <section class="card panel">
      <h2 class="panel-title">Rincian Per Layanan</h2>
      {#if report.byService.length === 0}
        <EmptyState
          title="Belum ada penjualan layanan pada tanggal ini"
          description="Transaksi yang selesai pada tanggal terpilih akan dirangkum di tabel ini."
        />
      {:else}
        <div class="table-wrap">
          <table class="table">
            <thead>
              <tr>
                <th>Layanan</th>
                <th class="num-col">Qty Terjual</th>
                <th class="num-col">Total Omzet</th>
              </tr>
            </thead>
            <tbody>
              {#each report.byService as srv (srv.serviceId)}
                <tr>
                  <td class="wrap-anywhere"><strong>{srv.name}</strong></td>
                  <td class="num-col">{formatQty(srv.qty, 0)}</td>
                  <td class="num-col"><strong>{formatRupiah(srv.total)}</strong></td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    </section>
  {/if}
</div>

<style>
  .date-controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .date-input {
    width: auto;
  }

  .state-box {
    padding: var(--space-6);
    text-align: center;
    color: var(--text-muted);
    font-size: var(--text-sm);
  }

  .date-banner {
    font-size: var(--text-sm);
    color: var(--text-secondary);
  }

  .kpi-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: var(--space-3);
  }

  .kpi-card {
    padding: var(--space-4);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .kpi-warn {
    border-color: var(--warning-border);
    background: var(--warning-soft);
  }

  .kpi-label {
    font-size: var(--text-xs);
    font-weight: 600;
    color: var(--text-muted);
  }

  .kpi-value {
    font-size: var(--text-2xl);
    font-weight: 800;
    color: var(--text-primary);
  }

  .report-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-4);
  }

  .panel {
    padding: var(--space-4);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .panel-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .panel-title {
    font-size: var(--text-base);
    font-weight: 700;
  }

  .method-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .method-row {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .method-top {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-2);
    font-size: var(--text-sm);
  }

  .method-name {
    font-weight: 600;
  }

  .method-stats {
    color: var(--text-secondary);
    font-size: var(--text-xs);
  }

  .bar-track {
    height: 8px;
    border-radius: var(--radius-full);
    background: var(--bg-subtle);
    border: 1px solid var(--border);
    overflow: hidden;
  }

  .bar-fill {
    height: 100%;
    background: var(--accent);
    border-radius: var(--radius-full);
  }

  .low-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .low-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: 8px 0;
    border-bottom: 1px solid var(--border);
  }

  .low-item:last-child {
    border-bottom: none;
  }

  .low-name {
    font-size: var(--text-sm);
    font-weight: 600;
    min-width: 0;
  }

  .ok-note {
    font-size: var(--text-sm);
    color: var(--success);
  }

  .muted-note {
    font-size: var(--text-sm);
    color: var(--text-muted);
  }

  @media (max-width: 960px) {
    .kpi-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .report-grid {
      grid-template-columns: 1fr;
    }
  }

  @media (max-width: 520px) {
    .kpi-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
