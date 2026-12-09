<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "$lib/api";
  import type { Transaction, TransactionStatus } from "$lib/types";
  import {
    extractErrorMessage,
    formatDateTime,
    formatQty,
    formatRupiah,
    offsetLocalISO,
    paymentMethodLabel,
    statusLabel,
    todayLocalISO,
  } from "$lib/utils/format";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { toast } from "$lib/stores/toast.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import ConfirmDialog from "$lib/components/ConfirmDialog.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import ErrorBanner from "$lib/components/ErrorBanner.svelte";

  const storeDisplayName = $derived(
    settingsStore.settings.storeName.trim() || "Toko Fotocopy",
  );

  let dateFrom = $state(todayLocalISO());
  let dateTo = $state(todayLocalISO());
  let statusFilter = $state<TransactionStatus | "">("");

  let transactions = $state<Transaction[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let rangeError = $state<string | null>(null);

  let selectedId = $state<string | null>(null);
  let selectedDetail = $state<Transaction | null>(null);
  let detailLoading = $state(false);
  let detailError = $state<string | null>(null);

  let voidTarget = $state<Transaction | null>(null);
  let voidBusy = $state(false);

  const activeQuickRange = $derived.by<"today" | "7days" | "all" | "custom">(() => {
    if (!dateFrom && !dateTo) return "all";
    const today = todayLocalISO();
    if (dateFrom === today && dateTo === today) return "today";
    if (dateFrom === offsetLocalISO(-6) && dateTo === today) return "7days";
    return "custom";
  });

  async function loadTransactions() {
    if (dateFrom && dateTo && dateFrom > dateTo) {
      rangeError = "Tanggal mulai harus sebelum atau sama dengan tanggal akhir.";
      loading = false;
      return;
    }

    rangeError = null;
    loading = true;
    error = null;
    try {
      const list = await api.transactionsList({
        dateFrom: dateFrom || undefined,
        dateTo: dateTo || undefined,
        status: statusFilter || undefined,
      });
      transactions = list;

      if (list.length === 0) {
        selectedId = null;
        selectedDetail = null;
        detailError = null;
      } else {
        const stillExists = list.find((t) => t.id === selectedId);
        const targetId = stillExists ? stillExists.id : list[0].id;
        await selectTransaction(targetId);
      }
    } catch (err) {
      error = extractErrorMessage(err);
    } finally {
      loading = false;
    }
  }

  async function selectTransaction(id: string) {
    selectedId = id;
    detailLoading = true;
    detailError = null;
    try {
      selectedDetail = await api.transactionGet(id);
    } catch (err) {
      detailError = extractErrorMessage(err);
      selectedDetail = null;
    } finally {
      detailLoading = false;
    }
  }

  function applyQuickRange(daysBack: number | "all") {
    if (daysBack === "all") {
      dateFrom = "";
      dateTo = "";
    } else {
      dateFrom = offsetLocalISO(-daysBack);
      dateTo = todayLocalISO();
    }
    loadTransactions();
  }

  async function handleVoidConfirm(reason?: string) {
    if (!voidTarget) return;
    voidBusy = true;
    try {
      const updated = await api.transactionVoid(voidTarget.id, reason);
      toast.success(
        `Transaksi ${updated.number} dibatalkan`,
        "Stok bahan otomatis dikembalikan.",
      );
      voidTarget = null;
      await loadTransactions();
    } catch (err) {
      toast.error("Gagal membatalkan transaksi", extractErrorMessage(err));
    } finally {
      voidBusy = false;
    }
  }

  onMount(() => {
    loadTransactions();
  });
</script>

<svelte:head>
  <title>{storeDisplayName} — Riwayat Transaksi</title>
</svelte:head>

<div class="page-shell">
  <header class="page-header">
    <div>
      <h1 class="page-title">Riwayat Transaksi</h1>
      <p class="page-subtitle">Daftar transaksi kasir, rincian item, dan pembatalan transaksi</p>
    </div>
    <button type="button" class="btn btn-secondary btn-sm" onclick={loadTransactions} disabled={loading}>
      <Icon name="refresh" size={14} />
      Muat Ulang
    </button>
  </header>

  <section class="card filter-card" aria-label="Filter riwayat transaksi">
    <div class="filter-grid">
      <label class="field">
        <span class="field-label">Dari Tanggal</span>
        <input
          type="date"
          name="dateFrom"
          class="input"
          bind:value={dateFrom}
          onchange={loadTransactions}
          aria-invalid={rangeError ? "true" : undefined}
          aria-describedby={rangeError ? "riwayat-range-error" : undefined}
        />
      </label>
      <label class="field">
        <span class="field-label">Sampai Tanggal</span>
        <input
          type="date"
          name="dateTo"
          class="input"
          bind:value={dateTo}
          onchange={loadTransactions}
          aria-invalid={rangeError ? "true" : undefined}
          aria-describedby={rangeError ? "riwayat-range-error" : undefined}
        />
      </label>
      <label class="field">
        <span class="field-label">Status</span>
        <select name="statusFilter" class="select" bind:value={statusFilter} onchange={loadTransactions}>
          <option value="">Semua Status</option>
          <option value="selesai">Selesai</option>
          <option value="batal">Batal</option>
        </select>
      </label>
      <div class="quick-range" role="group" aria-label="Pilihan rentang cepat">
        <button
          type="button"
          class={["btn btn-sm", activeQuickRange === "today" ? "btn-primary" : "btn-secondary"]}
          aria-pressed={activeQuickRange === "today"}
          onclick={() => applyQuickRange(0)}
        >
          Hari Ini
        </button>
        <button
          type="button"
          class={["btn btn-sm", activeQuickRange === "7days" ? "btn-primary" : "btn-secondary"]}
          aria-pressed={activeQuickRange === "7days"}
          onclick={() => applyQuickRange(6)}
        >
          7 Hari
        </button>
        <button
          type="button"
          class={["btn btn-sm", activeQuickRange === "all" ? "btn-primary" : "btn-secondary"]}
          aria-pressed={activeQuickRange === "all"}
          onclick={() => applyQuickRange("all")}
        >
          Semua
        </button>
      </div>
    </div>

    {#if rangeError}
      <p id="riwayat-range-error" class="filter-error wrap-word" role="alert">
        <Icon name="alert" size={14} />
        <span>{rangeError}</span>
      </p>
    {/if}
  </section>

  {#if error}
    <ErrorBanner message={error} onretry={loadTransactions} />
  {:else if loading}
    <div class="card state-box" role="status">Memuat riwayat transaksi…</div>
  {:else if transactions.length === 0}
    <EmptyState
      title="Belum ada transaksi"
      description="Tidak ada transaksi yang sesuai dengan rentang tanggal atau filter status ini."
    >
      {#snippet action()}
        <button type="button" class="btn btn-secondary btn-sm" onclick={() => applyQuickRange("all")}>
          Tampilkan Semua Transaksi
        </button>
      {/snippet}
    </EmptyState>
  {:else}
    <div class="split-view">
      <div class="table-wrap" role="region" aria-label="Daftar transaksi">
        <table class="table trx-table">
          <thead>
            <tr>
              <th>Nomor &amp; Waktu</th>
              <th class="col-desktop">Pelanggan</th>
              <th class="col-desktop">Metode</th>
              <th class="num-col col-desktop">Total</th>
              <th class="col-desktop">Status</th>
            </tr>
          </thead>
          <tbody>
            {#each transactions as trx (trx.id)}
              <tr
                class={["clickable", selectedId === trx.id && "selected"]}
                onclick={() => selectTransaction(trx.id)}
              >
                <td class="trx-main-cell">
                  <div class="trx-row-head">
                    <button
                      type="button"
                      class="trx-select-btn mono"
                      aria-pressed={selectedId === trx.id}
                      onclick={(e) => {
                        e.stopPropagation();
                        selectTransaction(trx.id);
                      }}
                    >
                      {trx.number}
                    </button>
                    <span
                      class={[
                        "badge",
                        "mobile-only-badge",
                        trx.status === "selesai" ? "badge-success" : "badge-danger",
                      ]}
                    >
                      {statusLabel(trx.status)}
                    </span>
                  </div>
                  <div class="trx-time tabular">{formatDateTime(trx.createdAt)}</div>
                  <div class="trx-mobile-meta">
                    <span class="wrap-word">{trx.customerName || "Pelanggan Umum"}</span>
                    <span aria-hidden="true">•</span>
                    <span>{paymentMethodLabel(trx.paymentMethod)}</span>
                    <span aria-hidden="true">•</span>
                    <strong class="tabular">{formatRupiah(trx.total)}</strong>
                  </div>
                </td>
                <td class="wrap-word col-desktop">
                  {trx.customerName || "Pelanggan Umum"}
                </td>
                <td class="col-desktop">{paymentMethodLabel(trx.paymentMethod)}</td>
                <td class="num-col col-desktop">
                  <strong>{formatRupiah(trx.total)}</strong>
                </td>
                <td class="col-desktop">
                  <span
                    class={["badge", trx.status === "selesai" ? "badge-success" : "badge-danger"]}
                  >
                    {statusLabel(trx.status)}
                  </span>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>

      <aside class="card detail-panel" aria-label="Detail transaksi" aria-busy={detailLoading}>
        {#if detailLoading}
          <div class="state-box" role="status">Memuat rincian transaksi…</div>
        {:else if detailError}
          <ErrorBanner
            message={detailError}
            onretry={selectedId ? () => selectedId && selectTransaction(selectedId) : undefined}
          />
        {:else if selectedDetail}
          <div class="detail-head">
            <div class="detail-head-info">
              <h2 class="mono detail-number">{selectedDetail.number}</h2>
              <div class="detail-date tabular">{formatDateTime(selectedDetail.createdAt)}</div>
            </div>
            <span
              class={[
                "badge",
                selectedDetail.status === "selesai" ? "badge-success" : "badge-danger",
              ]}
            >
              {statusLabel(selectedDetail.status)}
            </span>
          </div>

          <div class="detail-meta">
            <div class="meta-row">
              <span class="meta-label">Pelanggan</span>
              <span class="meta-value wrap-word">{selectedDetail.customerName || "Pelanggan Umum"}</span>
            </div>
            <div class="meta-row">
              <span class="meta-label">Metode Bayar</span>
              <span class="meta-value">{paymentMethodLabel(selectedDetail.paymentMethod)}</span>
            </div>
            {#if selectedDetail.note}
              <div class="meta-row">
                <span class="meta-label">Catatan</span>
                <span class="meta-value wrap-word">{selectedDetail.note}</span>
              </div>
            {/if}
          </div>

          <div class="detail-items">
            <h3 class="section-label">Daftar Layanan</h3>
            {#if selectedDetail.items && selectedDetail.items.length > 0}
              <ul class="item-list">
                {#each selectedDetail.items as item (item.id)}
                  <li class="item-row">
                    <div class="item-info">
                      <div class="item-name wrap-word">{item.nameSnapshot}</div>
                      <div class="item-sub tabular">
                        {formatQty(item.qty)} {item.unitSnapshot} × {formatRupiah(item.unitPrice)}
                      </div>
                    </div>
                    <div class="item-total tabular">{formatRupiah(item.subtotal)}</div>
                  </li>
                {/each}
              </ul>
            {:else}
              <p class="empty-items">Rincian item tidak tersedia.</p>
            {/if}
          </div>

          <div class="detail-totals tabular">
            <div class="tot-row">
              <span>Total</span>
              <strong>{formatRupiah(selectedDetail.total)}</strong>
            </div>
            <div class="tot-row">
              <span>Dibayar</span>
              <span>{formatRupiah(selectedDetail.paid)}</span>
            </div>
            <div class="tot-row">
              <span>Kembalian</span>
              <span>{formatRupiah(selectedDetail.change)}</span>
            </div>
          </div>

          {#if selectedDetail.status === "selesai"}
            <div class="detail-actions">
              <button
                type="button"
                class="btn btn-danger-outline"
                onclick={() => (voidTarget = selectedDetail)}
              >
                Batalkan Transaksi
              </button>
            </div>
          {/if}
        {:else}
          <div class="state-box">Pilih transaksi di tabel untuk melihat rincian.</div>
        {/if}
      </aside>
    </div>
  {/if}
</div>

<ConfirmDialog
  open={Boolean(voidTarget)}
  title={voidTarget ? `Batalkan ${voidTarget.number}?` : "Batalkan Transaksi?"}
  message={voidTarget
    ? `Transaksi ${voidTarget.number} senilai ${formatRupiah(voidTarget.total)} akan diubah menjadi BATAL dan stok yang terpakai akan dikembalikan.`
    : ""}
  confirmLabel="Batalkan Transaksi"
  cancelLabel="Kembali"
  danger={true}
  busy={voidBusy}
  withReason={true}
  reasonLabel="Alasan pembatalan (opsional)"
  onconfirm={handleVoidConfirm}
  oncancel={() => {
    if (!voidBusy) voidTarget = null;
  }}
/>

<style>
  .filter-card {
    padding: var(--space-4);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .filter-grid {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--space-3);
  }

  .filter-grid .field {
    flex: 1 1 155px;
    min-width: 140px;
  }

  .quick-range {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    margin-left: auto;
  }

  .filter-error {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--text-xs);
    font-weight: 600;
    color: var(--danger);
  }

  .state-box {
    padding: var(--space-6);
    text-align: center;
    color: var(--text-muted);
    font-size: var(--text-sm);
  }

  .split-view {
    display: grid;
    grid-template-columns: minmax(0, 1.35fr) minmax(300px, 1fr);
    gap: var(--space-4);
    align-items: start;
  }

  .trx-main-cell {
    min-width: 0;
  }

  .trx-row-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .trx-select-btn {
    background: transparent;
    border: none;
    padding: 4px 2px;
    margin: -4px -2px;
    min-height: 24px;
    font-weight: 700;
    font-size: var(--text-xs);
    color: var(--text-primary);
    text-align: start;
    white-space: nowrap;
    border-radius: var(--radius-sm);
    text-decoration: underline;
    text-decoration-color: transparent;
    text-underline-offset: 3px;
    transition: text-decoration-color 120ms ease, color 120ms ease;
  }

  @media (hover: hover) and (pointer: fine) {
    .trx-select-btn:hover {
      color: var(--accent);
      text-decoration-color: currentColor;
    }
  }

  .trx-select-btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .trx-time {
    font-size: var(--text-xs);
    color: var(--text-muted);
    margin-top: 2px;
  }

  .mobile-only-badge,
  .trx-mobile-meta {
    display: none;
  }

  .wrap-word {
    overflow-wrap: break-word;
    word-break: normal;
  }

  .detail-panel {
    padding: var(--space-4);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    position: sticky;
    top: var(--space-4);
    min-width: 0;
  }

  .detail-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-2);
    padding-bottom: var(--space-3);
    border-bottom: 1px solid var(--border);
  }

  .detail-head-info {
    min-width: 0;
  }

  .detail-number {
    font-weight: 700;
    font-size: var(--text-base);
    line-height: 1.3;
  }

  .detail-date {
    font-size: var(--text-xs);
    color: var(--text-muted);
    margin-top: 2px;
  }

  .detail-meta {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: var(--text-sm);
  }

  .meta-row {
    display: flex;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .meta-label {
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .meta-value {
    min-width: 0;
    text-align: end;
  }

  .section-label {
    font-size: var(--text-xs);
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-muted);
    margin-bottom: var(--space-2);
  }

  .item-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .item-row {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
    padding: 8px 0;
    border-bottom: 1px solid var(--border);
  }

  .item-row:last-child {
    border-bottom: none;
  }

  .item-info {
    min-width: 0;
  }

  .item-name {
    font-size: var(--text-sm);
    font-weight: 600;
  }

  .item-sub {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .item-total {
    font-size: var(--text-sm);
    font-weight: 700;
    white-space: nowrap;
  }

  .empty-items {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .detail-totals {
    border-top: 1px solid var(--border);
    padding-top: var(--space-3);
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: var(--text-sm);
  }

  .tot-row {
    display: flex;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .detail-actions {
    padding-top: var(--space-2);
    display: flex;
    justify-content: flex-end;
  }

  @media (max-width: 960px) {
    .split-view {
      grid-template-columns: 1fr;
    }
    .detail-panel {
      position: static;
    }
  }

  @media (max-width: 720px) {
    .quick-range {
      margin-left: 0;
      width: 100%;
    }
  }

  @media (max-width: 600px) {
    .col-desktop {
      display: none;
    }

    .mobile-only-badge {
      display: inline-flex;
    }

    .trx-mobile-meta {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 6px;
      margin-top: 6px;
      font-size: var(--text-xs);
      color: var(--text-secondary);
    }

    .meta-value {
      text-align: start;
    }
  }
</style>
