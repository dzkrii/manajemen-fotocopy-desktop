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

<Modal {open} {title} onclose={handleCancel} width="440px">
  <p class="confirm-msg wrap-anywhere">{message}</p>
  {#if withReason}
    <label class="field">
      <span class="field-label">{reasonLabel}</span>
      <input
        type="text"
        class="input"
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
      data-modal-initial-focus={danger ? "" : undefined}
      onclick={handleCancel}
      aria-disabled={busy ? "true" : undefined}
    >
      {cancelLabel}
    </button>
    <button
      type="button"
      class={["btn", danger ? "btn-danger" : "btn-primary"]}
      onclick={handleConfirm}
      aria-disabled={busy ? "true" : undefined}
    >
      {busy ? "Memproses…" : confirmLabel}
    </button>
  {/snippet}
</Modal>

<style>
  .confirm-msg {
    font-size: var(--text-sm);
    color: var(--text-secondary);
    line-height: 1.5;
    text-wrap: pretty;
  }

  :global(.modal-footer) .btn[aria-disabled="true"] {
    opacity: 0.5;
    cursor: not-allowed;
  }

  :global(.modal-footer) .btn[aria-disabled="true"]:active {
    transform: none;
  }
</style>
