<script lang="ts">
  import EmptyState from "$lib/components/EmptyState.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { formatQty, formatRupiah } from "$lib/utils/format";
  import type { KasirController } from "../../controller.svelte";
  import CartStepper from "./CartStepper.svelte";

  interface Props {
    ctl: KasirController;
    open: boolean;
    onClose: () => void;
    onProceed: () => void;
  }

  let { ctl, open, onClose, onProceed }: Props = $props();

  let confirmClear = $state(false);
  let closeBtnEl = $state<HTMLButtonElement | null>(null);

  $effect(() => {
    if (open) {
      confirmClear = false;
      queueMicrotask(() => closeBtnEl?.focus());
    }
  });

  function handleClearConfirm() {
    ctl.clearCart();
    confirmClear = false;
  }
</script>

{#if open}
  <div class="drawer-layer" role="dialog" aria-modal="true" aria-labelledby="drawer-title">
    <button
      type="button"
      class="drawer-backdrop"
      aria-label="Tutup laci keranjang"
      onclick={onClose}
    ></button>

    <aside class="drawer-panel">
      <header class="drawer-header">
        <div class="drawer-title-wrap">
          <h2 id="drawer-title" class="drawer-title">Ringkasan Keranjang</h2>
          <p class="drawer-subtitle tabular">
            {ctl.cartLines.length} jenis · {formatQty(ctl.totalItemsCount)} item
          </p>
        </div>

        <button
          bind:this={closeBtnEl}
          type="button"
          class="drawer-close"
          aria-label="Tutup keranjang"
          onclick={onClose}
        >
          <Icon name="close" size={20} />
        </button>
      </header>

      {#if ctl.cartLines.length > 0}
        <div class="drawer-toolbar">
          {#if confirmClear}
            <div class="clear-confirm">
              <span class="clear-confirm-text">Kosongkan semua item?</span>
              <div class="clear-confirm-actions">
                <button
                  type="button"
                  class="btn btn-danger btn-sm clear-btn"
                  onclick={handleClearConfirm}
                >
                  Ya, kosongkan
                </button>
                <button
                  type="button"
                  class="btn btn-secondary btn-sm clear-btn"
                  onclick={() => (confirmClear = false)}
                >
                  Batal
                </button>
              </div>
            </div>
          {:else}
            <button
              type="button"
              class="btn btn-danger-outline clear-trigger"
              onclick={() => (confirmClear = true)}
            >
              <Icon name="trash" size={16} />
              Kosongkan keranjang
            </button>
          {/if}
        </div>
      {/if}

      <div class="drawer-body">
        {#if ctl.cartLines.length === 0}
          <EmptyState
            title="Keranjang masih kosong"
            description="Ketuk ubin layanan atau chip +10 / +50 / +100 untuk mulai mengisi pesanan."
          >
            {#snippet action()}
              <button type="button" class="btn btn-secondary btn-lg" onclick={onClose}>
                Kembali pilih layanan
              </button>
            {/snippet}
          </EmptyState>
        {:else}
          <div class="drawer-list">
            {#each ctl.cartLines as line (line.service.id)}
              <CartStepper
                {line}
                onUpdateQty={(id, qty) => ctl.updateQty(id, qty)}
                onRemove={(id) => ctl.removeFromCart(id)}
              />
            {/each}
          </div>
        {/if}
      </div>

      <footer class="drawer-footer">
        <div class="drawer-total-row">
          <span class="drawer-total-label">Total tagihan</span>
          <span class="drawer-total-value tabular">{formatRupiah(ctl.totalAmount)}</span>
        </div>

        <button
          type="button"
          class="drawer-proceed-btn"
          disabled={ctl.cart.length === 0}
          onclick={onProceed}
        >
          <span>Lanjut bayar</span>
          <svg
            width="20"
            height="20"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2.2"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <path d="M5 12h14" />
            <path d="m12 5 7 7-7 7" />
          </svg>
        </button>
      </footer>
    </aside>
  </div>
{/if}

<style>
  .drawer-layer {
    position: fixed;
    inset: 0;
    z-index: 60;
    display: flex;
    justify-content: flex-end;
  }

  .drawer-backdrop {
    position: fixed;
    inset: 0;
    border: 0;
    padding: 0;
    background: rgba(15, 23, 42, 0.45);
    animation: loketFadeIn 180ms var(--ease-out);
  }

  .drawer-panel {
    position: relative;
    z-index: 1;
    width: min(440px, 94vw);
    height: 100%;
    max-height: 100dvh;
    overflow: hidden;
    background: var(--bg-app);
    border-left: 1px solid var(--border);
    box-shadow: var(--shadow-md);
    display: flex;
    flex-direction: column;
    animation: loketDrawerIn 200ms var(--ease-out);
  }

  @keyframes loketFadeIn {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }

  @keyframes loketDrawerIn {
    from {
      opacity: 0.7;
      transform: translateX(28px);
    }
    to {
      opacity: 1;
      transform: translateX(0);
    }
  }

  .drawer-header {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 14px 16px;
    background: var(--bg-surface);
    border-bottom: 1px solid var(--border);
  }

  .drawer-title-wrap {
    min-width: 0;
  }

  .drawer-title {
    font-size: var(--text-lg);
    font-weight: 700;
    color: var(--text-primary);
  }

  .drawer-subtitle {
    font-size: var(--text-xs);
    color: var(--text-secondary);
    margin-top: 2px;
  }

  .drawer-close {
    width: 48px;
    height: 48px;
    flex-shrink: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    color: var(--text-primary);
    transition:
      background-color 120ms ease,
      transform 100ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .drawer-close:hover {
      background: var(--bg-hover);
    }
  }

  .drawer-close:active {
    transform: scale(0.95);
  }

  .drawer-toolbar {
    flex-shrink: 0;
    padding: 10px 16px;
    background: var(--bg-surface);
    border-bottom: 1px solid var(--border);
  }

  .clear-trigger {
    min-height: 40px;
    width: 100%;
  }

  .clear-confirm {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }

  .clear-confirm-text {
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--danger);
  }

  .clear-confirm-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .clear-btn {
    min-height: 38px;
  }

  .drawer-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 14px 16px;
  }

  .drawer-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .drawer-footer {
    flex-shrink: 0;
    padding: 14px 16px 84px;
    background: var(--bg-surface);
    border-top: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .drawer-total-row {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px 12px;
  }

  .drawer-total-label {
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--text-secondary);
  }

  .drawer-total-value {
    font-size: clamp(1.2rem, 2.2vw, 1.5rem);
    font-weight: 800;
    color: var(--text-primary);
    overflow-wrap: anywhere;
  }

  .drawer-proceed-btn {
    width: 100%;
    min-height: 52px;
    padding: 12px 20px;
    border: 0;
    border-radius: var(--radius-md);
    background: var(--accent);
    color: var(--accent-contrast);
    font-size: var(--text-base);
    font-weight: 700;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    transition:
      background-color 120ms ease,
      transform 100ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .drawer-proceed-btn:hover:not(:disabled) {
      background: var(--accent-hover);
    }
  }

  .drawer-proceed-btn:active:not(:disabled) {
    transform: scale(0.98);
  }

  .drawer-proceed-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  @media (prefers-reduced-motion: reduce) {
    .drawer-backdrop,
    .drawer-panel {
      animation: none;
    }
  }
</style>
