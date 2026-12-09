<script lang="ts">
  import Icon from "$lib/components/Icon.svelte";
  import type { Transaction } from "$lib/types";
  import {
    formatDateTime,
    formatQty,
    formatRupiah,
    paymentMethodLabel,
    unitLabel,
  } from "$lib/utils/format";

  interface Props {
    transaction: Transaction;
    onNewTransaction: () => void;
  }

  let { transaction, onNewTransaction }: Props = $props();
  let newTrxBtn = $state<HTMLButtonElement | null>(null);

  $effect(() => {
    queueMicrotask(() => {
      newTrxBtn?.focus();
    });

    function handleKeydown(e: KeyboardEvent) {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        onNewTransaction();
      }
    }

    window.addEventListener("keydown", handleKeydown, true);
    return () => window.removeEventListener("keydown", handleKeydown, true);
  });
</script>

<div
  class="success-backdrop"
  role="presentation"
  onclick={(e) => {
    if (e.target === e.currentTarget) onNewTransaction();
  }}
>
  <div
    class="success-receipt"
    role="dialog"
    aria-modal="true"
    aria-labelledby="success-trx-title"
  >
    <div class="success-head">
      <div class="success-badge" aria-hidden="true">
        <Icon name="check" size={20} />
      </div>
      <div class="success-head-text">
        <h2 id="success-trx-title" class="success-title">Transaksi Berhasil</h2>
        <div class="success-meta">
          <span class="trx-number mono tabular">{transaction.number}</span>
          <span aria-hidden="true">·</span>
          <span>{formatDateTime(transaction.createdAt)}</span>
        </div>
      </div>
    </div>

    {#if transaction.customerName || transaction.note}
      <div class="success-customer">
        {#if transaction.customerName}
          <div class="meta-pair">
            <span class="meta-k">Pelanggan</span>
            <span class="meta-v wrap-anywhere">{transaction.customerName}</span>
          </div>
        {/if}
        {#if transaction.note}
          <div class="meta-pair">
            <span class="meta-k">Catatan</span>
            <span class="meta-v wrap-anywhere">{transaction.note}</span>
          </div>
        {/if}
      </div>
    {/if}

    {#if transaction.items && transaction.items.length > 0}
      <div class="success-divider" aria-hidden="true"></div>
      <ul class="success-items" aria-label="Rincian item transaksi">
        {#each transaction.items as item (item.id)}
          <li class="success-item">
            <div class="item-left">
              <span class="item-name wrap-anywhere">{item.nameSnapshot}</span>
              <span class="item-qty tabular mono">
                {formatQty(item.qty)} {unitLabel(item.unitSnapshot).toLowerCase()} × {formatRupiah(item.unitPrice)}
              </span>
            </div>
            <span class="item-sub tabular mono">{formatRupiah(item.subtotal)}</span>
          </li>
        {/each}
      </ul>
    {/if}

    <div class="success-divider" aria-hidden="true"></div>

    <div class="success-totals">
      <div class="summary-row">
        <span class="summary-label">Total ({paymentMethodLabel(transaction.paymentMethod)})</span>
        <span class="summary-val tabular mono wrap-anywhere">{formatRupiah(transaction.total)}</span>
      </div>
      <div class="summary-row">
        <span class="summary-label">Dibayar</span>
        <span class="summary-val tabular mono wrap-anywhere">{formatRupiah(transaction.paid)}</span>
      </div>
      <div class="summary-row change-highlight">
        <span class="change-lbl">Kembalian</span>
        <span class="change-amt tabular mono wrap-anywhere">{formatRupiah(transaction.change)}</span>
      </div>
    </div>

    <div class="success-actions">
      <button
        bind:this={newTrxBtn}
        type="button"
        class="btn btn-primary btn-lg new-trx-btn"
        onclick={onNewTransaction}
      >
        Transaksi baru
      </button>
    </div>
  </div>
</div>

<style>
  .success-backdrop {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: var(--backdrop);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px 16px 80px;
  }

  .success-receipt {
    width: 100%;
    max-width: 420px;
    max-height: calc(100vh - 104px);
    background: var(--bg-surface);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-md);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    transform-origin: center;
    animation: receipt-pop 170ms var(--ease-out);
  }

  @keyframes receipt-pop {
    from {
      opacity: 0;
      transform: scale(0.96);
    }
    to {
      opacity: 1;
      transform: scale(1);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .success-receipt {
      animation: none;
    }
  }

  .success-head {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 16px 18px 14px;
    background: var(--success-soft);
    border-bottom: 1px solid var(--success-border);
  }

  .success-badge {
    width: 38px;
    height: 38px;
    border-radius: 50%;
    background: var(--success);
    color: var(--success-contrast);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .success-head-text {
    min-width: 0;
  }

  .success-title {
    font-size: var(--text-lg);
    font-weight: 700;
    color: var(--text-primary);
    line-height: 1.25;
  }

  .success-meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 2px;
    font-size: var(--text-xs);
    color: var(--text-secondary);
  }

  .trx-number {
    font-weight: 700;
    color: var(--text-primary);
  }

  .success-customer {
    padding: 10px 18px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 12.5px;
    background: var(--bg-subtle);
  }

  .meta-pair {
    display: flex;
    justify-content: space-between;
    gap: 12px;
  }

  .meta-k {
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .meta-v {
    color: var(--text-primary);
    font-weight: 500;
    text-align: right;
  }

  .success-divider {
    border-top: 1.5px dashed var(--border-strong);
    flex-shrink: 0;
  }

  .success-items {
    list-style: none;
    margin: 0;
    padding: 10px 18px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-height: 0;
    flex: 1;
  }

  .success-item {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    font-size: 13px;
  }

  .item-left {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .item-name {
    font-weight: 600;
    color: var(--text-primary);
    line-height: 1.3;
  }

  .item-qty {
    font-size: 11.5px;
    color: var(--text-muted);
  }

  .item-sub {
    font-weight: 600;
    color: var(--text-primary);
    white-space: nowrap;
    flex-shrink: 0;
  }

  .success-totals {
    padding: 12px 18px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    background: var(--bg-subtle);
    flex-shrink: 0;
  }

  .summary-row {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    font-size: 13px;
    min-width: 0;
  }

  .summary-label {
    color: var(--text-secondary);
    flex-shrink: 0;
  }

  .summary-val {
    font-weight: 600;
    color: var(--text-primary);
    text-align: right;
  }

  .change-highlight {
    margin-top: 4px;
    padding: 8px 10px;
    border-radius: var(--radius-md);
    background: var(--success-soft);
    border: 1px solid var(--success-border);
  }

  .change-lbl {
    font-size: 13px;
    font-weight: 700;
    color: var(--success);
  }

  .change-amt {
    font-size: var(--text-lg);
    font-weight: 800;
    color: var(--success);
    text-align: right;
  }

  .success-actions {
    padding: 12px 18px 16px;
    border-top: 1px solid var(--border);
    background: var(--bg-surface);
    flex-shrink: 0;
  }

  .new-trx-btn {
    width: 100%;
  }
</style>
