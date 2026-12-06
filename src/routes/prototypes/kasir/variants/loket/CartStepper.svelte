<script lang="ts">
  import Icon from "$lib/components/Icon.svelte";
  import { formatQty, formatRupiah, unitLabel } from "$lib/utils/format";
  import type { CartLine } from "../../controller.svelte";
  import { clampQtyInput } from "./helpers";

  interface Props {
    line: CartLine;
    onUpdateQty: (serviceId: string, qty: number) => void;
    onRemove: (serviceId: string) => void;
  }

  let { line, onUpdateQty, onRemove }: Props = $props();

  let editing = $state(false);
  let draftQty = $state("");

  const displayQty = $derived(editing ? draftQty : String(line.qty));

  function handleFocus(e: FocusEvent) {
    editing = true;
    draftQty = String(line.qty);
    const input = e.currentTarget as HTMLInputElement;
    input.select();
  }

  function handleInput(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const cleaned = input.value.replaceAll(/[^\d]/g, "");
    draftQty = cleaned;
    const parsed = clampQtyInput(cleaned);
    if (parsed !== null && parsed > 0) {
      onUpdateQty(line.service.id, parsed);
    }
  }

  function handleBlur() {
    const parsed = clampQtyInput(draftQty);
    editing = false;
    if (parsed === null) {
      return;
    }
    if (parsed <= 0) {
      onRemove(line.service.id);
    } else {
      onUpdateQty(line.service.id, parsed);
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === "Enter") {
      (e.currentTarget as HTMLInputElement).blur();
    } else if (e.key === "Escape") {
      editing = false;
      (e.currentTarget as HTMLInputElement).blur();
    }
  }
</script>

<div class="cart-row">
  <div class="cart-row-top">
    <div class="cart-row-info">
      <div class="cart-row-name wrap-anywhere">{line.service.name}</div>
      <div class="cart-row-meta">
        <span class="tabular">
          {formatRupiah(line.unitPrice)}/{unitLabel(line.service.unit)}
        </span>
        {#if line.appliedTier}
          <span class="tier-pill">
            Tier ≥{formatQty(line.appliedTier.minQty)}
          </span>
          {#if line.unitPrice < line.service.price}
            <span class="base-strike tabular">
              {formatRupiah(line.service.price)}
            </span>
          {/if}
        {/if}
      </div>
    </div>
    <div class="cart-row-subtotal tabular">{formatRupiah(line.subtotal)}</div>
  </div>

  <div class="cart-row-controls">
    <div class="stepper" role="group" aria-label="Atur jumlah {line.service.name}">
      <button
        type="button"
        class="step-btn"
        aria-label="Kurangi 1 {line.service.name}"
        onclick={() => onUpdateQty(line.service.id, line.qty - 1)}
      >
        <Icon name="minus" size={18} />
      </button>
      <input
        type="text"
        inputmode="numeric"
        class="qty-input tabular"
        aria-label="Jumlah {line.service.name}"
        value={displayQty}
        onfocus={handleFocus}
        oninput={handleInput}
        onblur={handleBlur}
        onkeydown={handleKeydown}
      />
      <button
        type="button"
        class="step-btn"
        aria-label="Tambah 1 {line.service.name}"
        onclick={() => onUpdateQty(line.service.id, line.qty + 1)}
      >
        <Icon name="plus" size={18} />
      </button>
    </div>

    <button
      type="button"
      class="remove-btn"
      aria-label="Hapus {line.service.name}"
      title="Hapus dari keranjang"
      onclick={() => onRemove(line.service.id)}
    >
      <Icon name="trash" size={18} />
    </button>
  </div>
</div>

<style>
  .cart-row {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border);
    background: var(--bg-surface);
  }

  .cart-row-top {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 10px;
    min-width: 0;
  }

  .cart-row-info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .cart-row-name {
    font-size: var(--text-base);
    font-weight: 600;
    color: var(--text-primary);
    line-height: 1.35;
  }

  .cart-row-meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    font-size: var(--text-xs);
    color: var(--text-secondary);
  }

  .tier-pill {
    display: inline-flex;
    align-items: center;
    padding: 1px 7px;
    border-radius: var(--radius-full);
    background: var(--success-soft);
    border: 1px solid var(--success-border);
    color: var(--success);
    font-weight: 600;
    white-space: nowrap;
    flex-shrink: 0;
  }

  .base-strike {
    color: var(--text-muted);
    text-decoration: line-through;
  }

  .cart-row-subtotal {
    font-size: var(--text-base);
    font-weight: 700;
    color: var(--text-primary);
    white-space: nowrap;
    flex-shrink: 0;
    padding-top: 1px;
  }

  .cart-row-controls {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .stepper {
    display: flex;
    align-items: center;
    flex: 1;
    min-width: 0;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg-subtle);
    overflow: hidden;
  }

  .step-btn {
    width: 48px;
    height: 48px;
    flex-shrink: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 0;
    background: transparent;
    color: var(--text-primary);
    transition:
      background-color 120ms ease,
      transform 100ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .step-btn:hover {
      background: var(--bg-hover);
    }
  }

  .step-btn:active {
    transform: scale(0.95);
    background: var(--bg-active);
  }

  .qty-input {
    flex: 1;
    min-width: 52px;
    height: 48px;
    border: 0;
    border-left: 1px solid var(--border);
    border-right: 1px solid var(--border);
    background: var(--bg-surface);
    color: var(--text-primary);
    text-align: center;
    font-size: var(--text-base);
    font-weight: 700;
    padding: 0 6px;
  }

  .qty-input:focus {
    outline: none;
    background: var(--accent-soft);
  }

  .remove-btn {
    width: 48px;
    height: 48px;
    flex-shrink: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 1px solid var(--danger-border);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    color: var(--danger);
    transition:
      background-color 120ms ease,
      transform 100ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .remove-btn:hover {
      background: var(--danger-soft);
    }
  }

  .remove-btn:active {
    transform: scale(0.95);
  }
</style>
