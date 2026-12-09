<script lang="ts">
  import Modal from "$lib/components/Modal.svelte";

  interface Props {
    open: boolean;
    title: string;
    message: string;
    confirmLabel?: string;
    cancelLabel?: string;
    danger?: boolean;
    busy?: boolean;
    withReason?: boolean;
    reasonLabel?: string;
    reasonPlaceholder?: string;
    onconfirm: (reason?: string) => void;
    oncancel: () => void;
  }

  let {
    open,
    title,
    message,
    confirmLabel = "Konfirmasi",
    cancelLabel = "Batal",
    danger = false,
    busy = false,
    withReason = false,
    reasonLabel = "Alasan (opsional)",
    reasonPlaceholder = "Contoh: salah input jumlah / pelanggan batal",
    onconfirm,
    oncancel,
  }: Props = $props();

  let reason = $state("");

  $effect(() => {
    if (open) {
      reason = "";
    }
  });

  function handleCancel() {
    if (busy) return;
    oncancel();
  }

  function handleConfirm() {
    if (busy) return;
    onconfirm(withReason ? reason : undefined);
  }
</script>

<Modal
  {open}
  {title}
  description={withReason ? undefined : message}
  variant={withReason ? "default" : "confirm"}
  {danger}
  closeOnBackdrop={!busy}
  initialFocus={withReason ? "auto" : danger ? "dialog" : "auto"}
  onclose={handleCancel}
  width="460px"
>
  {#if withReason}
    <p class="confirm-msg wrap-anywhere">{message}</p>
    <label class="field confirm-field">
      <span class="field-label">{reasonLabel}</span>
      <input
        type="text"
        class="input confirm-input"
        placeholder={reasonPlaceholder}
        bind:value={reason}
        disabled={busy}
      />
    </label>
  {/if}
  {#snippet footer()}
    <button
      type="button"
      class="btn btn-secondary"
      onclick={handleCancel}
      aria-disabled={busy ? "true" : undefined}
    >
      {cancelLabel}
    </button>
    <button
      type="button"
      class={["btn", danger ? "btn-danger" : "btn-primary", "confirm-submit"]}
      data-modal-initial-focus={!withReason && !danger ? "" : undefined}
      onclick={handleConfirm}
      aria-disabled={busy ? "true" : undefined}
    >
      <span class="btn-label-slot">
        {#if busy}
          <span class="btn-label-state">
            <span class="btn-spinner" aria-hidden="true"></span>
            <span>Memproses…</span>
          </span>
        {:else}
          <span class="btn-label-state">{confirmLabel}</span>
        {/if}
      </span>
    </button>
  {/snippet}
</Modal>

<style>
  .confirm-msg {
    font-size: 13px;
    font-weight: 500;
    color: var(--text-secondary);
    line-height: 20px;
    text-wrap: pretty;
  }

  .confirm-field :global(.field-label) {
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    color: var(--text-primary);
  }

  .confirm-input {
    min-height: 36px;
    border: none;
    border-radius: var(--radius-sm);
    background: var(--bg-hover);
    color: var(--text-primary);
    font-size: 13px;
    line-height: 20px;
    padding: 8px 12px;
    transition: background-color 150ms var(--ease-out);
  }

  .confirm-input:focus {
    background: var(--bg-active);
    box-shadow: 0 0 0 2px var(--text-muted);
    outline: none;
  }

  :global(:root[data-theme="gelap"]) .confirm-input,
  :global(:root[data-theme="malam"]) .confirm-input {
    background: var(--bg-subtle);
  }

  :global(:root[data-theme="gelap"]) .confirm-input:focus,
  :global(:root[data-theme="malam"]) .confirm-input:focus {
    background: var(--bg-hover);
  }

  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme])) .confirm-input {
      background: var(--bg-subtle);
    }
    :global(:root:not([data-theme])) .confirm-input:focus {
      background: var(--bg-hover);
    }
  }

  .btn-label-slot {
    display: inline-grid;
    place-items: center;
  }

  .btn-label-state {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
  }

  .btn-spinner {
    width: 14px;
    height: 14px;
    border-radius: var(--radius-full);
    border: 1.5px solid currentColor;
    border-top-color: transparent;
    animation: confirm-spin 650ms linear infinite;
  }

  @keyframes confirm-spin {
    to {
      transform: rotate(360deg);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .btn-spinner {
      animation: none;
      opacity: 0.75;
    }
  }

  @media (pointer: coarse) {
    .confirm-input {
      font-size: 16px;
    }
  }

  @media screen and (max-width: 47.99rem) {
    .confirm-msg {
      font-size: 15px;
      line-height: 24px;
    }

    .confirm-input {
      min-height: 44px;
    }
  }
</style>
