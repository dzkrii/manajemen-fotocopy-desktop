<script lang="ts">
  import Icon from "$lib/components/Icon.svelte";
  import type { CartLine } from "../../../kasir/controller.svelte";
  import { formatQty, formatRupiah } from "$lib/utils/format";

  interface Props {
    line: CartLine;
    onUpdateQty: (serviceId: string, qty: number) => void;
    onRemove: (serviceId: string) => void;
  }

  let { line, onUpdateQty, onRemove }: Props = $props();

  let editing = $state(false);
  let draft = $state("");

  const displayQty = $derived(editing ? draft : String(line.qty));

  function handleFocus(e: FocusEvent & { currentTarget: HTMLInputElement }) {
    editing = true;
    draft = String(line.qty);
    e.currentTarget.select();
  }

  function handleInput(e: Event & { currentTarget: HTMLInputElement }) {
    const digits = e.currentTarget.value.replaceAll(/[^\d]/g, "");
    draft = digits;
    if (digits === "") return;

    const parsed = Number.parseInt(digits, 10);
    if (!Number.isFinite(parsed)) return;
    if (parsed > 1_000_000) {
      draft = "1000000";
      onUpdateQty(line.service.id, 1_000_000);
    } else if (parsed > 0) {
      onUpdateQty(line.service.id, parsed);
    }
  }

  function handleBlur() {
    if (!editing) return;
    editing = false;
    if (draft === "") return;
    const parsed = Number.parseInt(draft, 10);
    if (Number.isFinite(parsed) && parsed <= 0) {
      onRemove(line.service.id);
    }
  }

  function handleKeydown(e: KeyboardEvent & { currentTarget: HTMLInputElement }) {
    if (e.key === "Enter") {
      e.preventDefault();
      e.currentTarget.blur();
    } else if (e.key === "Escape") {
      editing = false;
      draft = String(line.qty);
      e.currentTarget.blur();
    }
  }
</script>

<li class="receipt-line">
  <div class="line-top">
    <span class="line-name wrap-anywhere" title={line.service.name}>
      {line.service.name}
    </span>
    <button
      type="button"
      class="line-remove"
      aria-label="Hapus {line.service.name}"
      onclick={() => onRemove(line.service.id)}
    >
      <Icon name="close" size={13} />
    </button>
  </div>

  <div class="line-bottom">
    <div class="line-unit-wrap">
      <span class="line-unit tabular mono">@ {formatRupiah(line.unitPrice)}</span>
      {#if line.appliedTier}
        <span
          class="tier-badge tabular"
          title="Harga grosir aktif untuk {formatQty(line.appliedTier.minQty)}+ (normal {formatRupiah(line.service.price)})"
        >
          Tier {formatQty(line.appliedTier.minQty)}+
        </span>
      {/if}
    </div>

    <div class="line-controls">
      <div class="qty-stepper">
        <button
          type="button"
          class="step-btn"
          aria-label="Kurangi jumlah {line.service.name}"
          onclick={() => {
            if (line.qty <= 1) {
              onRemove(line.service.id);
            } else {
              onUpdateQty(line.service.id, line.qty - 1);
            }
          }}
        >
          <Icon name="minus" size={12} />
        </button>
        <input
          type="text"
          inputmode="numeric"
          class="qty-input tabular mono"
          style:width="calc({Math.max(4, displayQty.length)}ch + 16px)"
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
          aria-label="Tambah jumlah {line.service.name}"
          onclick={() => onUpdateQty(line.service.id, line.qty + 1)}
        >
          <Icon name="plus" size={12} />
        </button>
      </div>

      <span class="line-subtotal tabular mono">{formatRupiah(line.subtotal)}</span>
    </div>
  </div>
</li>

<style>
  .receipt-line {
    display: flex;
    flex-direction: column;
    gap: 1px;
    padding: 3px 12px;
    border-bottom: 1px dashed var(--border);
    min-width: 0;
    animation: row-enter 140ms var(--ease-out);
  }

  .receipt-line:last-child {
    border-bottom: none;
  }

  @keyframes row-enter {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .receipt-line {
      animation: none;
    }
  }

  .line-top {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 8px;
    min-width: 0;
  }

  .line-name {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-primary);
    line-height: 1.28;
    min-width: 0;
    flex: 1;
  }

  .line-remove {
    flex-shrink: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-muted);
    transition:
      background-color 120ms ease,
      color 120ms ease;
  }

  @media (hover: hover) and (pointer: fine) {
    .line-remove:hover {
      background: var(--danger-soft);
      color: var(--danger);
    }
  }

  .line-bottom {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 6px 8px;
    min-width: 0;
  }

  .line-unit-wrap {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
    flex-wrap: wrap;
  }

  .line-unit {
    font-size: 11.5px;
    color: var(--text-muted);
    white-space: nowrap;
  }

  .tier-badge {
    display: inline-flex;
    align-items: center;
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--success-soft);
    border: 1px solid var(--success-border);
    color: var(--success);
    font-size: 10.5px;
    font-weight: 600;
    line-height: 1.35;
    white-space: nowrap;
    flex-shrink: 0;
  }

  .line-controls {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    margin-left: auto;
    min-width: 0;
    flex-wrap: wrap;
    justify-content: flex-end;
  }

  .qty-stepper {
    display: inline-flex;
    align-items: center;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    background: var(--bg-subtle);
    overflow: hidden;
    flex-shrink: 0;
  }

  .step-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--text-secondary);
  }

  @media (hover: hover) and (pointer: fine) {
    .step-btn:hover {
      background: var(--bg-hover);
      color: var(--text-primary);
    }
  }

  .qty-input {
    min-width: 46px;
    max-width: 84px;
    height: 21px;
    padding: 0 5px;
    border: 0;
    border-left: 1px solid var(--border);
    border-right: 1px solid var(--border);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 12px;
    font-weight: 600;
    text-align: center;
  }

  .qty-input:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
    background: var(--accent-soft);
  }

  .line-subtotal {
    font-size: 12.5px;
    font-weight: 700;
    color: var(--text-primary);
    white-space: nowrap;
    text-align: right;
  }
</style>
