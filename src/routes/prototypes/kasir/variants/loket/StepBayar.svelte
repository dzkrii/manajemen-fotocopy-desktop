<script lang="ts">
  import EmptyState from "$lib/components/EmptyState.svelte";
  import ErrorBanner from "$lib/components/ErrorBanner.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import type { PaymentMethod } from "$lib/types";
  import { PAYMENT_METHODS, formatQty, formatRupiah } from "$lib/utils/format";
  import type { KasirController } from "../../controller.svelte";
  import CartStepper from "./CartStepper.svelte";
  import {
    appendPaidDigits,
    formatDigitsDisplay,
    popPaidDigit,
    sanitizePaidDigits,
  } from "./helpers";

  interface Props {
    ctl: KasirController;
    onBack: () => void;
  }

  let { ctl, onBack }: Props = $props();

  let paidEditing = $state(false);
  let paidDraft = $state("");

  const isCash = $derived(ctl.paymentMethod === "tunai");
  const hasItems = $derived(ctl.cart.length > 0);
  const isUnderpaid = $derived(hasItems && ctl.paidAmount < ctl.totalAmount);
  const isExact = $derived(hasItems && ctl.paidAmount === ctl.totalAmount);

  const paidInputDisplay = $derived.by(() => {
    if (!isCash) {
      return ctl.totalAmount > 0 ? formatDigitsDisplay(String(ctl.totalAmount)) : "0";
    }
    if (paidEditing) {
      return paidDraft;
    }
    return formatDigitsDisplay(ctl.paidInput);
  });

  const quickDenominations = $derived([
    { label: "Uang pas", amount: ctl.totalAmount, key: "exact" },
    { label: "10rb", amount: 10_000, key: "10k" },
    { label: "20rb", amount: 20_000, key: "20k" },
    { label: "50rb", amount: 50_000, key: "50k" },
    { label: "100rb", amount: 100_000, key: "100k" },
  ]);

  function selectPaymentMethod(method: PaymentMethod) {
    ctl.submitError = null;
    ctl.paymentMethod = method;
    paidEditing = false;
  }

  function handleKeypadAppend(digits: string) {
    if (!isCash || !hasItems) return;
    ctl.submitError = null;
    paidEditing = false;
    ctl.paidInput = appendPaidDigits(ctl.paidInput, digits);
  }

  function handleKeypadBackspace() {
    if (!isCash || !hasItems) return;
    ctl.submitError = null;
    paidEditing = false;
    ctl.paidInput = popPaidDigit(ctl.paidInput);
  }

  function handleKeypadClear() {
    if (!isCash || !hasItems) return;
    ctl.submitError = null;
    paidEditing = false;
    ctl.paidInput = "";
  }

  function handleQuickCash(amount: number) {
    if (!isCash || !hasItems) return;
    paidEditing = false;
    ctl.setQuickCash(amount);
  }

  function handlePaidFocus(e: FocusEvent) {
    if (!isCash) return;
    paidEditing = true;
    paidDraft = sanitizePaidDigits(ctl.paidInput);
    const input = e.currentTarget as HTMLInputElement;
    queueMicrotask(() => input.select());
  }

  function handlePaidInput(e: Event) {
    if (!isCash) return;
    const input = e.currentTarget as HTMLInputElement;
    const digits = sanitizePaidDigits(input.value);
    paidDraft = digits;
    ctl.submitError = null;
    ctl.paidInput = digits;
  }

  function handlePaidBlur() {
    paidEditing = false;
  }

  function handleInputEnter(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      void ctl.checkout();
    }
  }
</script>

<div class="bayar-wrap">
  <header class="bayar-topbar">
    <div class="bayar-top-left">
      <button type="button" class="back-btn" onclick={onBack}>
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
          <path d="m12 19-7-7 7-7" />
          <path d="M19 12H5" />
        </svg>
        <span>Kembali</span>
      </button>

      <div class="bayar-title-group">
        <span class="step-pill">Langkah 2 / 2</span>
        <h1 class="bayar-heading">Pembayaran</h1>
      </div>
    </div>

    <div class="bayar-top-total">
      <span class="top-total-items tabular">{formatQty(ctl.totalItemsCount)} item</span>
      <span class="top-total-sep" aria-hidden="true">•</span>
      <span class="top-total-amount tabular">{formatRupiah(ctl.totalAmount)}</span>
    </div>
  </header>

  <div class="bayar-body">
    <div class="bayar-grid">
      <!-- Left Column: Editable Order Summary -->
      <section class="order-card" aria-labelledby="order-heading">
        <div class="order-header">
          <div class="order-header-left">
            <h2 id="order-heading" class="section-title">Ringkasan Pesanan</h2>
            <span class="order-count tabular">{ctl.cartLines.length} jenis</span>
          </div>
          <button type="button" class="add-more-btn" onclick={onBack}>
            <Icon name="plus" size={16} />
            <span>Tambah</span>
          </button>
        </div>

        <div class="order-list">
          {#if ctl.cartLines.length === 0}
            <EmptyState
              title="Pesanan kosong"
              description="Semua layanan dihapus. Kembali ke langkah pilih untuk menambahkan layanan."
            >
              {#snippet action()}
                <button type="button" class="btn btn-primary btn-lg" onclick={onBack}>
                  Pilih layanan
                </button>
              {/snippet}
            </EmptyState>
          {:else}
            {#each ctl.cartLines as line (line.service.id)}
              <CartStepper
                {line}
                onUpdateQty={(id, qty) => ctl.updateQty(id, qty)}
                onRemove={(id) => ctl.removeFromCart(id)}
              />
            {/each}
          {/if}
        </div>

        <div class="order-footer">
          <div class="note-row">
            <label for="loket-note" class="sr-only">Catatan transaksi (opsional)</label>
            <input
              id="loket-note"
              type="text"
              class="note-input"
              placeholder="Catatan (opsional, mis. ambil jam 4)"
              bind:value={ctl.note}
              onkeydown={handleInputEnter}
            />
          </div>

          <div class="order-total-row">
            <span class="order-total-label">Total tagihan</span>
            <span class="order-total-value tabular">{formatRupiah(ctl.totalAmount)}</span>
          </div>
        </div>
      </section>

      <!-- Right Column: Payment Method, Status, Denominations, Keypad, Customer & Submit -->
      <section class="pay-card" aria-label="Area pembayaran">
        <div class="method-group" role="radiogroup" aria-label="Metode pembayaran">
          {#each PAYMENT_METHODS as method (method.value)}
            {@const active = ctl.paymentMethod === method.value}
            <button
              type="button"
              role="radio"
              aria-checked={active}
              class={["method-btn", active && "active"]}
              onclick={() => selectPaymentMethod(method.value)}
            >
              {method.label}
            </button>
          {/each}
        </div>

        <div class="amount-status-grid">
          <div class="received-box">
            <label for="loket-paid-input" class="box-label">
              Diterima
              {#if !isCash}
                <span class="auto-badge">Pas</span>
              {/if}
            </label>
            <div class="received-input-wrap">
              <span class="currency-prefix" aria-hidden="true">Rp</span>
              <input
                id="loket-paid-input"
                type="text"
                inputmode="numeric"
                class="received-input tabular"
                placeholder="0"
                readonly={!isCash}
                disabled={!hasItems}
                value={paidInputDisplay}
                onfocus={handlePaidFocus}
                oninput={handlePaidInput}
                onblur={handlePaidBlur}
                onkeydown={handleInputEnter}
              />
            </div>
          </div>

          <div
            class={[
              "change-box",
              !hasItems
                ? "neutral"
                : isUnderpaid
                  ? "shortage"
                  : "ready",
            ]}
            aria-live="polite"
          >
            <span class="change-label">
              {#if !hasItems}
                Kembalian
              {:else if isUnderpaid}
                Kurang
              {:else if isExact}
                Uang Pas
              {:else}
                Kembalian
              {/if}
            </span>
            <span class="change-amount tabular">
              {#if !hasItems}
                Rp 0
              {:else if isUnderpaid}
                {formatRupiah(ctl.totalAmount - ctl.paidAmount)}
              {:else}
                {formatRupiah(ctl.changeAmount)}
              {/if}
            </span>
          </div>
        </div>

        <div class="denom-row" role="group" aria-label="Pecahan uang cepat">
          {#each quickDenominations as item (item.key)}
            {@const isSelected =
              isCash &&
              hasItems &&
              ctl.paidAmount === item.amount &&
              item.amount > 0}
            <button
              type="button"
              class={["denom-btn tabular", isSelected && "active"]}
              disabled={!isCash || !hasItems || (item.key === "exact" && ctl.totalAmount <= 0)}
              onclick={() => handleQuickCash(item.amount)}
            >
              {item.label}
            </button>
          {/each}
        </div>

        <div class="numpad-grid" role="group" aria-label="Keypad nominal uang">
          <button
            type="button"
            class="num-key tabular"
            disabled={!isCash || !hasItems}
            onclick={() => handleKeypadAppend("7")}
          >
            7
          </button>
          <button
            type="button"
            class="num-key tabular"
            disabled={!isCash || !hasItems}
            onclick={() => handleKeypadAppend("8")}
          >
            8
          </button>
          <button
            type="button"
            class="num-key tabular"
            disabled={!isCash || !hasItems}
            onclick={() => handleKeypadAppend("9")}
          >
            9
          </button>
          <button
            type="button"
            class="num-key num-key-action num-key-backspace"
            aria-label="Hapus satu digit"
            disabled={!isCash || !hasItems}
            onclick={handleKeypadBackspace}
          >
            <svg
              width="22"
              height="22"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path d="M21 4H8l-7 8 7 8h13a2 2 0 0 0 2-2V6a2 2 0 0 0-2-2z" />
              <line x1="18" y1="9" x2="12" y2="15" />
              <line x1="12" y1="9" x2="18" y2="15" />
            </svg>
            <span>Hapus</span>
          </button>

          <button
            type="button"
            class="num-key tabular"
            disabled={!isCash || !hasItems}
            onclick={() => handleKeypadAppend("4")}
          >
            4
          </button>
          <button
            type="button"
            class="num-key tabular"
            disabled={!isCash || !hasItems}
            onclick={() => handleKeypadAppend("5")}
          >
            5
          </button>
          <button
            type="button"
            class="num-key tabular"
            disabled={!isCash || !hasItems}
            onclick={() => handleKeypadAppend("6")}
          >
            6
          </button>

          <button
            type="button"
            class="num-key tabular"
            disabled={!isCash || !hasItems}
            onclick={() => handleKeypadAppend("1")}
          >
            1
          </button>
          <button
            type="button"
            class="num-key tabular"
            disabled={!isCash || !hasItems}
            onclick={() => handleKeypadAppend("2")}
          >
            2
          </button>
          <button
            type="button"
            class="num-key tabular"
            disabled={!isCash || !hasItems}
            onclick={() => handleKeypadAppend("3")}
          >
            3
          </button>
          <button
            type="button"
            class="num-key num-key-action num-key-clear"
            aria-label="Kosongkan nominal"
            disabled={!isCash || !hasItems}
            onclick={handleKeypadClear}
          >
            C
          </button>

          <button
            type="button"
            class="num-key tabular"
            disabled={!isCash || !hasItems}
            onclick={() => handleKeypadAppend("0")}
          >
            0
          </button>
          <button
            type="button"
            class="num-key tabular"
            disabled={!isCash || !hasItems}
            onclick={() => handleKeypadAppend("00")}
          >
            00
          </button>
          <button
            type="button"
            class="num-key tabular"
            disabled={!isCash || !hasItems}
            onclick={() => handleKeypadAppend("000")}
          >
            000
          </button>
        </div>

        <div class="customer-row">
          <label for="loket-customer" class="sr-only">Nama pelanggan (opsional)</label>
          <input
            id="loket-customer"
            type="text"
            class="customer-input"
            placeholder="Nama pelanggan (opsional)"
            bind:value={ctl.customerName}
            onkeydown={handleInputEnter}
          />
        </div>

        {#if ctl.submitError}
          <ErrorBanner message={ctl.submitError} />
        {/if}

        <button
          type="button"
          class={["finish-btn", isUnderpaid && "insufficient"]}
          disabled={!hasItems || ctl.submitting}
          onclick={() => ctl.checkout()}
        >
          {#if ctl.submitting}
            <span>Menyimpan transaksi...</span>
          {:else}
            <Icon name="check" size={20} />
            <span>Selesai</span>
          {/if}
        </button>
      </section>
    </div>
  </div>
</div>

<style>
  .bayar-wrap {
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    min-height: 100%;
    width: 100%;
  }

  .bayar-topbar {
    position: sticky;
    top: 0;
    z-index: 20;
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-3);
    padding: 10px var(--space-5);
    background: var(--bg-surface);
    border-bottom: 1px solid var(--border);
    box-shadow: var(--shadow-sm);
  }

  .bayar-top-left {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .back-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    min-height: 48px;
    padding: 8px 18px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-strong);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: var(--text-base);
    font-weight: 600;
    white-space: nowrap;
    transition:
      background-color 120ms ease,
      transform 100ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .back-btn:hover {
      background: var(--bg-hover);
    }
  }

  .back-btn:active {
    transform: scale(0.97);
  }

  .bayar-title-group {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .step-pill {
    display: inline-flex;
    align-items: center;
    padding: 4px 10px;
    border-radius: var(--radius-full);
    background: var(--accent-soft);
    border: 1px solid var(--accent-border);
    color: var(--accent);
    font-size: var(--text-xs);
    font-weight: 700;
    white-space: nowrap;
    flex-shrink: 0;
  }

  .bayar-heading {
    font-size: var(--text-xl);
    font-weight: 700;
    letter-spacing: -0.01em;
    color: var(--text-primary);
    white-space: nowrap;
  }

  .bayar-top-total {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 8px 14px;
    border-radius: var(--radius-full);
    background: var(--bg-subtle);
    border: 1px solid var(--border);
    white-space: nowrap;
  }

  .top-total-items {
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--text-secondary);
  }

  .top-total-sep {
    color: var(--text-muted);
  }

  .top-total-amount {
    font-size: var(--text-base);
    font-weight: 800;
    color: var(--text-primary);
  }

  .bayar-body {
    padding: 12px var(--space-5) 8px;
    max-width: 1320px;
    width: 100%;
    margin: 0 auto;
    flex: 1;
    display: flex;
    flex-direction: column;
  }

  .bayar-grid {
    display: grid;
    grid-template-columns: minmax(0, 0.92fr) minmax(0, 1.08fr);
    gap: var(--space-4);
    align-items: start;
  }

  .order-card {
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-sm);
    display: flex;
    flex-direction: column;
    max-height: clamp(480px, calc(100vh - 156px), 760px);
    min-height: 420px;
    overflow: hidden;
  }

  .order-header {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 12px 14px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-surface);
  }

  .order-header-left {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
  }

  .section-title {
    font-size: var(--text-base);
    font-weight: 700;
    color: var(--text-primary);
  }

  .order-count {
    font-size: var(--text-xs);
    font-weight: 600;
    color: var(--text-muted);
    white-space: nowrap;
  }

  .add-more-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 40px;
    padding: 6px 12px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-strong);
    background: var(--bg-subtle);
    color: var(--text-primary);
    font-size: var(--text-xs);
    font-weight: 700;
    white-space: nowrap;
    transition:
      background-color 120ms ease,
      transform 100ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .add-more-btn:hover {
      background: var(--bg-hover);
    }
  }

  .add-more-btn:active {
    transform: scale(0.96);
  }

  .order-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: var(--bg-subtle);
  }

  .order-footer {
    flex-shrink: 0;
    padding: 12px 14px;
    border-top: 1px solid var(--border);
    background: var(--bg-surface);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .note-input {
    width: 100%;
    min-height: 42px;
    padding: 8px 12px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg-subtle);
    color: var(--text-primary);
    font-size: var(--text-sm);
  }

  .note-input:focus {
    outline: none;
    border-color: var(--accent);
    background: var(--bg-surface);
    box-shadow: 0 0 0 3px var(--accent-soft);
  }

  .order-total-row {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 6px 12px;
  }

  .order-total-label {
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--text-secondary);
  }

  .order-total-value {
    font-size: clamp(1.15rem, 2.2vw, 1.5rem);
    font-weight: 800;
    color: var(--text-primary);
    overflow-wrap: anywhere;
  }

  .pay-card {
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-sm);
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .method-group {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
  }

  .method-btn {
    min-height: 48px;
    padding: 8px 10px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-strong);
    background: var(--bg-subtle);
    color: var(--text-secondary);
    font-size: var(--text-base);
    font-weight: 700;
    transition:
      background-color 120ms ease,
      border-color 120ms ease,
      color 120ms ease,
      transform 100ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .method-btn:hover:not(.active) {
      background: var(--bg-hover);
      color: var(--text-primary);
    }
  }

  .method-btn:active {
    transform: scale(0.97);
  }

  .method-btn.active {
    background: var(--accent-soft);
    border: 2px solid var(--accent);
    color: var(--accent);
  }

  .amount-status-grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.05fr);
    gap: 8px;
  }

  .received-box {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    padding: 8px 12px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-strong);
    background: var(--bg-subtle);
    min-width: 0;
  }

  .box-label {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    font-size: var(--text-xs);
    font-weight: 700;
    color: var(--text-secondary);
  }

  .auto-badge {
    padding: 1px 6px;
    border-radius: var(--radius-full);
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 10px;
    font-weight: 700;
  }

  .received-input-wrap {
    display: flex;
    align-items: baseline;
    gap: 4px;
    min-width: 0;
  }

  .currency-prefix {
    font-size: var(--text-sm);
    font-weight: 700;
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .received-input {
    width: 100%;
    min-width: 0;
    border: 0;
    background: transparent;
    color: var(--text-primary);
    font-size: clamp(1.1rem, 2vw, 1.45rem);
    font-weight: 800;
    padding: 2px 0 0;
  }

  .received-input:focus {
    outline: none;
  }

  .received-box:focus-within {
    border-color: var(--accent);
    background: var(--bg-surface);
    box-shadow: 0 0 0 3px var(--accent-soft);
  }

  .change-box {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    padding: 8px 12px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border);
    min-width: 0;
    text-align: right;
  }

  .change-box.neutral {
    background: var(--bg-subtle);
    color: var(--text-muted);
  }

  .change-box.shortage {
    background: var(--danger-soft);
    border-color: var(--danger-border);
    color: var(--danger);
  }

  .change-box.ready {
    background: var(--success-soft);
    border-color: var(--success-border);
    color: var(--success);
  }

  .change-label {
    font-size: var(--text-xs);
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.03em;
  }

  .change-amount {
    font-size: clamp(1.05rem, 2vw, 1.75rem);
    font-weight: 800;
    line-height: 1.15;
    overflow-wrap: anywhere;
  }

  .denom-row {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 6px;
  }

  .denom-btn {
    min-height: 48px;
    padding: 4px 4px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-strong);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: var(--text-xs);
    font-weight: 700;
    white-space: nowrap;
    transition:
      background-color 120ms ease,
      border-color 120ms ease,
      transform 100ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .denom-btn:hover:not(:disabled) {
      background: var(--bg-hover);
      border-color: var(--accent-border);
    }
  }

  .denom-btn:active:not(:disabled) {
    transform: scale(0.96);
  }

  .denom-btn.active {
    background: var(--accent-soft);
    border-color: var(--accent);
    color: var(--accent);
  }

  .denom-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .numpad-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    grid-template-rows: repeat(4, minmax(48px, auto));
    gap: 6px;
  }

  .num-key {
    min-height: 48px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-strong);
    background: var(--bg-subtle);
    color: var(--text-primary);
    font-size: var(--text-lg);
    font-weight: 700;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    user-select: none;
    transition:
      background-color 120ms ease,
      transform 90ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .num-key:hover:not(:disabled) {
      background: var(--bg-hover);
    }
  }

  .num-key:active:not(:disabled) {
    transform: scale(0.95);
    background: var(--bg-active);
  }

  .num-key:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .num-key-action {
    flex-direction: column;
    gap: 2px;
    font-size: var(--text-xs);
    font-weight: 700;
  }

  .num-key-backspace {
    grid-column: 4;
    grid-row: 1 / span 2;
    background: var(--bg-surface);
  }

  .num-key-clear {
    grid-column: 4;
    grid-row: 3 / span 2;
    background: var(--danger-soft);
    border-color: var(--danger-border);
    color: var(--danger);
    font-size: var(--text-lg);
  }

  @media (hover: hover) and (pointer: fine) {
    .num-key-clear:hover:not(:disabled) {
      background: var(--danger-border);
    }
  }

  .customer-input {
    width: 100%;
    min-height: 44px;
    padding: 8px 12px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: var(--text-sm);
  }

  .customer-input:focus {
    outline: none;
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-soft);
  }

  .finish-btn {
    width: 100%;
    min-height: 52px;
    padding: 12px 20px;
    border: 0;
    border-radius: var(--radius-md);
    background: #047857;
    color: #ffffff;
    font-size: var(--text-lg);
    font-weight: 800;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    transition:
      background-color 120ms ease,
      opacity 120ms ease,
      transform 100ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .finish-btn:hover:not(:disabled):not(.insufficient) {
      background: #065f46;
    }
  }

  .finish-btn:active:not(:disabled) {
    transform: scale(0.98);
  }

  .finish-btn.insufficient {
    background: var(--bg-subtle);
    border: 1px solid var(--border-strong);
    color: var(--text-secondary);
  }

  .finish-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  @container (max-width: 680px) {
    .bayar-body {
      padding: 12px var(--space-4);
    }

    .bayar-grid {
      grid-template-columns: 1fr;
    }

    .order-card {
      max-height: none;
      min-height: 0;
    }

    .amount-status-grid {
      grid-template-columns: 1fr;
    }

    .change-box {
      text-align: left;
    }
  }
</style>
