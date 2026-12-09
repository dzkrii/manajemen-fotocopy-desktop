<script lang="ts">
  import { segmentedIndicator } from "$lib/actions/segmentedIndicator";
  import ConfirmDialog from "$lib/components/ConfirmDialog.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import type { KasirController } from "../../../kasir/controller.svelte";
  import { formatQty, formatRupiah, PAYMENT_METHODS } from "$lib/utils/format";
  import ReceiptLine from "./ReceiptLine.svelte";

  interface Props {
    ctl: KasirController;
    paidInputEl?: HTMLInputElement | null;
  }

  let { ctl, paidInputEl = $bindable(null) }: Props = $props();

  let customerOpen = $state(false);
  let confirmClearOpen = $state(false);
  let paidFocused = $state(false);

  const idrFormatter = new Intl.NumberFormat("id-ID", {
    maximumFractionDigits: 0,
  });

  const QUICK_CASH_CHIPS = [
    { label: "5rb", amount: 5_000 },
    { label: "10rb", amount: 10_000 },
    { label: "20rb", amount: 20_000 },
    { label: "50rb", amount: 50_000 },
    { label: "100rb", amount: 100_000 },
  ] as const;

  const isCash = $derived(ctl.paymentMethod === "tunai");
  const hasCustomerInfo = $derived(
    ctl.customerName.trim().length > 0 || ctl.note.trim().length > 0,
  );
  const shortfall = $derived(Math.max(0, ctl.totalAmount - ctl.paidAmount));
  const isInsufficient = $derived(
    ctl.cart.length > 0 && ctl.paidAmount < ctl.totalAmount,
  );

  const displayedPaidValue = $derived(
    paidFocused
      ? ctl.paidInput
      : ctl.paidAmount > 0
        ? idrFormatter.format(ctl.paidAmount)
        : "",
  );

  function handlePaidFocus(e: FocusEvent & { currentTarget: HTMLInputElement }) {
    paidFocused = true;
    ctl.paidInput = ctl.paidAmount > 0 ? String(ctl.paidAmount) : "";
    e.currentTarget.select();
  }

  function handlePaidInput(e: Event & { currentTarget: HTMLInputElement }) {
    ctl.submitError = null;
    ctl.paidInput = e.currentTarget.value.replaceAll(/[^\d]/g, "");
  }

  function handlePaidBlur() {
    paidFocused = false;
  }

  async function handleCheckoutClick() {
    const trx = await ctl.checkout();
    if (!trx && isCash && isInsufficient) {
      paidInputEl?.focus();
    }
  }
</script>

<aside class="struk-panel" aria-label="Struk transaksi berjalan">
  <header class="struk-header">
    <div class="struk-title-group">
      <h2 class="struk-title">Struk berjalan</h2>
      <span class="struk-count tabular mono">
        {formatQty(ctl.cart.length)} baris · {formatQty(ctl.totalItemsCount)} qty
      </span>
    </div>
    <button
      type="button"
      class="clear-btn"
      disabled={ctl.cart.length === 0 || ctl.submitting}
      onclick={() => (confirmClearOpen = true)}
      aria-label="Kosongkan struk"
    >
      <Icon name="trash" size={13} />
      <span>Kosongkan</span>
    </button>
  </header>

  <div class="customer-fold">
    <button
      type="button"
      class="customer-toggle"
      aria-expanded={customerOpen}
      onclick={() => {
        customerOpen = !customerOpen;
      }}
    >
      <span class="customer-toggle-label">
        {#if hasCustomerInfo && !customerOpen}
          <span class="customer-dot" aria-hidden="true"></span>
          <span class="truncate">
            {ctl.customerName.trim() || "Catatan tersimpan"}
          </span>
        {:else}
          <span>Pelanggan &amp; catatan (opsional)</span>
        {/if}
      </span>
      <span class="customer-chevron" aria-hidden="true">
        {customerOpen ? "Tutup" : "Isi"}
      </span>
    </button>

    {#if customerOpen}
      <div class="customer-fields">
        <label class="sr-only" for="etalase-customer-name">Nama pelanggan</label>
        <input
          id="etalase-customer-name"
          type="text"
          class="compact-input"
          placeholder="Nama pelanggan (opsional)"
          bind:value={ctl.customerName}
          maxlength="100"
        />
        <label class="sr-only" for="etalase-note">Catatan transaksi</label>
        <input
          id="etalase-note"
          type="text"
          class="compact-input"
          placeholder="Catatan (mis. jilid warna biru)"
          bind:value={ctl.note}
          maxlength="200"
        />
      </div>
    {/if}
  </div>

  <div class="receipt-perforation" aria-hidden="true"></div>

  <div class="struk-lines-wrap">
    {#if ctl.cartLines.length === 0}
      <div class="struk-empty">
        <p class="struk-empty-title">Belum ada item di struk</p>
        <p class="struk-empty-desc">
          Klik layanan di etalase atau tekan <span class="kbd">/</span> untuk mencari cepat.
        </p>
      </div>
    {:else}
      <ul class="struk-lines" aria-label="Daftar item struk">
        {#each ctl.cartLines as line (line.service.id)}
          <ReceiptLine
            {line}
            onUpdateQty={(id, qty) => ctl.updateQty(id, qty)}
            onRemove={(id) => ctl.removeFromCart(id)}
          />
        {/each}
      </ul>
    {/if}
  </div>

  <footer class="struk-footer">
    <div class="receipt-perforation" aria-hidden="true"></div>

    <div class="total-row">
      <span class="total-label">TOTAL</span>
      <span class="total-value tabular mono wrap-anywhere">
        {formatRupiah(ctl.totalAmount)}
      </span>
    </div>

    <div class="payment-methods" use:segmentedIndicator role="radiogroup" aria-label="Metode pembayaran">
      {#each PAYMENT_METHODS as pm (pm.value)}
        {@const active = ctl.paymentMethod === pm.value}
        <button
          type="button"
          role="radio"
          aria-checked={active}
          class={["pm-btn", active && "active"]}
          onclick={() => {
            ctl.submitError = null;
            ctl.paymentMethod = pm.value;
          }}
        >
          {pm.label}
        </button>
      {/each}
    </div>

    <div class="pay-input-block">
      <div class="pay-field-row">
        <label class="pay-label" for="etalase-paid-input">Bayar</label>
        <div class={["pay-input-wrap", !isCash && "readonly"]}>
          <span class="pay-prefix mono" aria-hidden="true">Rp</span>
          <input
            bind:this={paidInputEl}
            id="etalase-paid-input"
            type="text"
            inputmode="numeric"
            class="pay-input tabular mono"
            placeholder="0"
            disabled={!isCash || ctl.submitting}
            value={displayedPaidValue}
            onfocus={handlePaidFocus}
            oninput={handlePaidInput}
            onblur={handlePaidBlur}
            onkeydown={(e) => {
              if (e.key === "Enter" && !e.ctrlKey && !e.metaKey) {
                e.preventDefault();
                void handleCheckoutClick();
              }
            }}
          />
          {#if isCash && ctl.paidAmount > 0}
            <button
              type="button"
              class="pay-clear"
              aria-label="Reset nominal bayar"
              onclick={() => {
                ctl.submitError = null;
                ctl.paidInput = "";
              }}
            >
              <Icon name="close" size={12} />
            </button>
          {/if}
        </div>
      </div>

      {#if isCash}
        <div class="quick-cash-grid" aria-label="Nominal uang cepat">
          <button
            type="button"
            class={[
              "cash-chip",
              ctl.totalAmount > 0 && ctl.paidAmount === ctl.totalAmount && "active",
            ]}
            disabled={ctl.totalAmount <= 0 || ctl.submitting}
            onclick={() => ctl.setQuickCash(ctl.totalAmount)}
          >
            Uang pas
          </button>
          {#each QUICK_CASH_CHIPS as chip (chip.amount)}
            <button
              type="button"
              class={["cash-chip tabular", ctl.paidAmount === chip.amount && "active"]}
              disabled={ctl.submitting}
              onclick={() => ctl.setQuickCash(chip.amount)}
            >
              {chip.label}
            </button>
          {/each}
        </div>
      {/if}
    </div>

    <div
      class={[
        "change-row",
        ctl.cart.length === 0
          ? "neutral"
          : isInsufficient
            ? "shortfall"
            : "enough",
      ]}
      aria-live="polite"
    >
      {#if ctl.cart.length === 0}
        <span class="change-label">Kembalian</span>
        <span class="change-value tabular mono">Rp 0</span>
      {:else if isInsufficient}
        <span class="change-label">Kurang</span>
        <span class="change-value tabular mono wrap-anywhere">
          -{formatRupiah(shortfall)}
        </span>
      {:else}
        <span class="change-label">Kembalian</span>
        <span class="change-value tabular mono wrap-anywhere">
          {formatRupiah(ctl.changeAmount)}
        </span>
      {/if}
    </div>

    {#if ctl.submitError}
      <div class="submit-error" role="alert">
        <Icon name="alert" size={14} />
        <span class="wrap-word">{ctl.submitError}</span>
      </div>
    {/if}

    <button
      type="button"
      class={[
        "checkout-btn",
        isInsufficient && "blocked",
      ]}
      disabled={!ctl.canSubmit}
      aria-disabled={!ctl.canSubmit}
      onclick={() => void handleCheckoutClick()}
    >
      <span class="checkout-text">
        {#if ctl.submitting}
          Menyimpan transaksi…
        {:else if ctl.cart.length === 0}
          Bayar
        {:else if isInsufficient}
          Nominal kurang ({formatRupiah(shortfall)})
        {:else}
          Bayar · {formatRupiah(ctl.totalAmount)}
        {/if}
      </span>
      <span class="checkout-kbd" aria-hidden="true">Ctrl+Enter</span>
    </button>
  </footer>
</aside>

<ConfirmDialog
  open={confirmClearOpen}
  title="Kosongkan struk?"
  message="Semua item di struk berjalan akan dihapus. Transaksi belum disimpan."
  confirmLabel="Kosongkan Struk"
  danger={true}
  onconfirm={() => {
    ctl.clearCart();
    confirmClearOpen = false;
  }}
  oncancel={() => (confirmClearOpen = false)}
/>

<style>
  .struk-panel {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    min-width: 0;
    background: var(--tactile-card);
    border: 0;
    border-radius: var(--radius-md);
    box-shadow: var(--shadow-card);
    overflow: hidden;
  }

  .struk-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 7px 12px;
    background: var(--bg-subtle);
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
  }

  .struk-title-group {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: 2px 8px;
    min-width: 0;
  }

  .struk-title {
    font-size: var(--text-sm);
    font-weight: 700;
    color: var(--text-primary);
    line-height: 1.25;
  }

  .struk-count {
    font-size: 11px;
    color: var(--text-muted);
    line-height: 1.3;
  }

  .clear-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    min-height: 26px;
    padding: 3px 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 11.5px;
    font-weight: 600;
    flex-shrink: 0;
  }

  .clear-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  @media (hover: hover) and (pointer: fine) {
    .clear-btn:hover:not(:disabled) {
      border-color: var(--danger-border);
      background: var(--danger-soft);
      color: var(--danger);
    }
  }

  .customer-fold {
    flex-shrink: 0;
    background: var(--bg-surface);
  }

  .customer-toggle {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 4px 12px;
    border: 0;
    background: transparent;
    color: var(--text-secondary);
    font-size: 11.5px;
    text-align: left;
  }

  @media (hover: hover) and (pointer: fine) {
    .customer-toggle:hover {
      background: var(--bg-hover);
      color: var(--text-primary);
    }
  }

  .customer-toggle-label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    font-weight: 500;
  }

  .customer-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
    flex-shrink: 0;
  }

  .customer-chevron {
    font-size: 11px;
    font-weight: 600;
    color: var(--accent);
    flex-shrink: 0;
  }

  .customer-fields {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 2px 14px 10px;
  }

  .compact-input {
    width: 100%;
    min-width: 0;
    height: 30px;
    padding: 4px 9px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    background: var(--bg-subtle);
    color: var(--text-primary);
    font-size: 12.5px;
  }

  .compact-input:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: 1px;
    border-color: var(--accent);
    background: var(--bg-surface);
  }

  .receipt-perforation {
    height: 0;
    border-top: 1.5px dashed var(--border-strong);
    flex-shrink: 0;
  }

  .struk-lines-wrap {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
  }

  .struk-lines {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .struk-empty {
    height: 100%;
    min-height: 120px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    padding: 16px 20px;
    gap: 4px;
  }

  .struk-empty-title {
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--text-secondary);
  }

  .struk-empty-desc {
    font-size: var(--text-xs);
    color: var(--text-muted);
    line-height: 1.45;
  }

  .struk-footer {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding: 0 12px 8px;
    background: var(--bg-subtle);
  }

  .struk-footer .receipt-perforation {
    margin: 0 -12px;
  }

  .total-row {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 10px;
    padding-top: 1px;
    min-width: 0;
  }

  .total-label {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .total-value {
    font-size: clamp(1.15rem, 1.7vw, 1.4rem);
    font-weight: 800;
    color: var(--text-primary);
    line-height: 1.15;
    text-align: right;
  }

  .payment-methods {
    --seg-indicator-bg: var(--tactile-raised);
    --seg-indicator-shadow: var(--shadow-button);
    --seg-indicator-radius: var(--radius-sm);
    --seg-duration: 160ms;
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 3px;
    padding: 2px;
    border-radius: var(--radius-md);
    background: var(--bg-app);
    border: 1px solid var(--border);
  }

  .pm-btn {
    min-height: 24px;
    padding: 2px 6px;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-secondary);
    font-size: 11.5px;
    font-weight: 600;
    transition: color 150ms var(--ease-out);
  }

  .pm-btn.active {
    color: var(--text-primary);
  }

  .pay-input-block {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .pay-field-row {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .pay-label {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-secondary);
    flex-shrink: 0;
    width: 38px;
  }

  .pay-input-wrap {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 4px;
    height: 30px;
    padding: 0 8px;
    border: 0;
    border-radius: var(--radius-sm);
    background: var(--tactile-well);
  }

  .pay-input-wrap:focus-within {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--accent-soft);
  }

  .pay-input-wrap.readonly {
    background: var(--bg-app);
    opacity: 0.85;
  }

  .pay-prefix {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .pay-input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: transparent;
    color: var(--text-primary);
    font-size: 14px;
    font-weight: 700;
    text-align: right;
  }

  .pay-input:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: 1px;
  }

  .pay-clear {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    border: 0;
    border-radius: var(--radius-sm);
    background: var(--bg-subtle);
    color: var(--text-muted);
    flex-shrink: 0;
  }

  @media (hover: hover) and (pointer: fine) {
    .pay-clear:hover {
      background: var(--bg-hover);
      color: var(--text-primary);
    }
  }

  .quick-cash-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(52px, 1fr));
    gap: 3px;
  }

  .cash-chip {
    min-height: 25px;
    padding: 2px 3px;
    border: 0;
    border-radius: var(--radius-sm);
    background: var(--tactile-raised);
    box-shadow: var(--shadow-button);
    color: var(--text-primary);
    font-size: 11px;
    font-weight: 600;
    white-space: nowrap;
    transition: transform var(--motion-fast) var(--ease-out);
  }

  .cash-chip:active:not(:disabled) {
    transform: scale(var(--press-scale));
  }

  .cash-chip:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .cash-chip.active {
    background: var(--accent-soft);
    border-color: var(--accent-border);
    color: var(--accent);
  }

  @media (hover: hover) and (pointer: fine) {
    .cash-chip:hover:not(:disabled):not(.active) {
      background: var(--bg-hover);
    }
  }

  .change-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 5px 9px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border);
    min-width: 0;
  }

  .change-row.neutral {
    background: var(--bg-surface);
    color: var(--text-muted);
  }

  .change-row.enough {
    background: var(--success-soft);
    border-color: var(--success-border);
    color: var(--success);
  }

  .change-row.shortfall {
    background: var(--danger-soft);
    border-color: var(--danger-border);
    color: var(--danger);
  }

  .change-label {
    font-size: 12px;
    font-weight: 600;
    flex-shrink: 0;
  }

  .change-value {
    font-size: 14px;
    font-weight: 800;
    text-align: right;
  }

  .submit-error {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    padding: 6px 9px;
    border-radius: var(--radius-sm);
    background: var(--danger-soft);
    border: 1px solid var(--danger-border);
    color: var(--danger);
    font-size: 12px;
    font-weight: 500;
    line-height: 1.35;
  }

  .checkout-btn {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    width: 100%;
    min-height: 36px;
    padding: 7px 11px;
    border: 1px solid transparent;
    border-radius: var(--radius-md);
    background: var(--accent-solid);
    color: var(--accent-contrast);
    font-size: 13.5px;
    font-weight: 700;
    transition:
      background-color 120ms ease,
      transform 100ms var(--ease-out);
  }

  .checkout-btn:active:not(:disabled) {
    transform: scale(0.985);
  }

  .checkout-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .checkout-btn.blocked {
    background: var(--bg-surface);
    border-color: var(--danger-border);
    color: var(--danger);
  }

  @media (hover: hover) and (pointer: fine) {
    .checkout-btn:hover:not(:disabled):not(.blocked) {
      background: var(--accent-solid-hover);
    }

    .checkout-btn.blocked:hover:not(:disabled) {
      background: var(--danger-soft);
    }
  }

  .checkout-text {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .checkout-kbd {
    flex-shrink: 0;
    padding: 1px 6px;
    border-radius: 4px;
    background: var(--accent-kbd-bg);
    font-family: var(--font-mono);
    font-size: 10.5px;
    font-weight: 600;
  }

  .checkout-btn.blocked .checkout-kbd {
    background: var(--danger-soft);
    color: var(--danger);
  }
  @media (pointer: coarse) {
    .compact-input, .pay-input-wrap { min-height: 44px; font-size: 16px; }
    .pay-input { font-size: 16px; }
    .cash-chip, .pm-btn, .clear-btn, .customer-toggle, .checkout-btn { min-height: 44px; }
  }
</style>
