<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "$lib/components/Icon.svelte";
  import type { Transaction } from "$lib/types";
  import { formatDateTime, formatRupiah, paymentMethodLabel } from "$lib/utils/format";

  interface Props {
    transaction: Transaction;
    animateEntrance?: boolean;
    onNewTransaction: () => void;
  }

  let { transaction, animateEntrance = true, onNewTransaction }: Props = $props();

  let newBtnEl = $state<HTMLButtonElement | null>(null);

  onMount(() => {
    queueMicrotask(() => newBtnEl?.focus());
  });
</script>

<div class="success-stage">
  <section
    class={["success-card", animateEntrance && "animate-in"]}
    aria-labelledby="success-title"
  >
    <div class="success-head">
      <div class="success-icon" aria-hidden="true">
        <Icon name="check" size={28} />
      </div>
      <div class="success-meta">
        <h1 id="success-title" class="success-title">Transaksi Berhasil</h1>
        <div class="trx-badges">
          <span class="trx-number mono">{transaction.number}</span>
          <span class="trx-method">{paymentMethodLabel(transaction.paymentMethod)}</span>
          <span class="trx-time">{formatDateTime(transaction.createdAt)}</span>
        </div>
      </div>
    </div>

    <div class="change-hero">
      <span class="change-hero-label">
        {transaction.change === 0 ? "Kembalian (Uang Pas)" : "Kembalian"}
      </span>
      <span class="change-hero-value tabular">
        {formatRupiah(transaction.change)}
      </span>
    </div>

    <dl class="summary-grid">
      <div class="summary-item">
        <dt>Total Tagihan</dt>
        <dd class="tabular">{formatRupiah(transaction.total)}</dd>
      </div>
      <div class="summary-item">
        <dt>Nominal Diterima</dt>
        <dd class="tabular">{formatRupiah(transaction.paid)}</dd>
      </div>
      {#if transaction.customerName}
        <div class="summary-item">
          <dt>Pelanggan</dt>
          <dd class="wrap-anywhere">{transaction.customerName}</dd>
        </div>
      {/if}
      {#if transaction.note}
        <div class="summary-item">
          <dt>Catatan</dt>
          <dd class="wrap-anywhere">{transaction.note}</dd>
        </div>
      {/if}
    </dl>

    <button
      bind:this={newBtnEl}
      type="button"
      class="new-trx-btn"
      onclick={onNewTransaction}
    >
      <span>Transaksi baru</span>
      <span class="btn-kbd" aria-hidden="true">Enter</span>
    </button>
  </section>
</div>

<style>
  .success-stage {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--space-5);
  }

  .success-card {
    width: 100%;
    max-width: 560px;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-md);
    padding: var(--space-6);
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }

  .success-card.animate-in {
    animation: loketSuccessIn 180ms var(--ease-out);
  }

  @keyframes loketSuccessIn {
    from {
      opacity: 0;
      transform: scale(0.97);
    }
    to {
      opacity: 1;
      transform: scale(1);
    }
  }

  .success-head {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
  }

  .success-icon {
    width: 52px;
    height: 52px;
    flex-shrink: 0;
    border-radius: var(--radius-full);
    background: var(--success-soft);
    border: 1px solid var(--success-border);
    color: var(--success);
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .success-meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .success-title {
    font-size: var(--text-xl);
    font-weight: 800;
    color: var(--text-primary);
  }

  .trx-badges {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
  }

  .trx-number {
    padding: 2px 8px;
    border-radius: var(--radius-sm);
    background: var(--bg-subtle);
    border: 1px solid var(--border-strong);
    color: var(--text-primary);
    font-size: var(--text-xs);
    font-weight: 700;
    white-space: nowrap;
  }

  .trx-method {
    padding: 2px 8px;
    border-radius: var(--radius-full);
    background: var(--accent-soft);
    border: 1px solid var(--accent-border);
    color: var(--accent);
    font-size: var(--text-xs);
    font-weight: 700;
    white-space: nowrap;
  }

  .trx-time {
    font-size: var(--text-xs);
    color: var(--text-muted);
    white-space: nowrap;
  }

  .change-hero {
    padding: var(--space-5);
    border-radius: var(--radius-lg);
    background: var(--success-soft);
    border: 2px solid var(--success-border);
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 6px;
  }

  .change-hero-label {
    font-size: var(--text-sm);
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--success);
  }

  .change-hero-value {
    font-size: clamp(2.1rem, 5vw, 3.25rem);
    font-weight: 900;
    line-height: 1.1;
    color: var(--success);
    overflow-wrap: anywhere;
  }

  .summary-grid {
    margin: 0;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border-radius: var(--radius-md);
    background: var(--bg-subtle);
    border: 1px solid var(--border);
  }

  .summary-item {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .summary-item dt {
    font-size: var(--text-xs);
    font-weight: 600;
    color: var(--text-muted);
  }

  .summary-item dd {
    margin: 0;
    font-size: var(--text-base);
    font-weight: 700;
    color: var(--text-primary);
  }

  .new-trx-btn {
    width: 100%;
    min-height: 56px;
    padding: 12px 24px;
    border: 0;
    border-radius: var(--radius-md);
    background: var(--accent);
    color: var(--accent-contrast);
    font-size: var(--text-lg);
    font-weight: 800;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    transition:
      background-color 120ms ease,
      transform 100ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .new-trx-btn:hover {
      background: var(--accent-hover);
    }
  }

  .new-trx-btn:active {
    transform: scale(0.98);
  }

  .btn-kbd {
    padding: 2px 8px;
    border-radius: 5px;
    background: rgba(255, 255, 255, 0.18);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    font-weight: 700;
  }

  @media (prefers-reduced-motion: reduce) {
    .success-card.animate-in {
      animation: none;
    }
  }
</style>
