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
</script>

<Modal {open} {title} onclose={oncancel} width="440px">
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
    <button type="button" class="btn btn-secondary" onclick={oncancel} disabled={busy}>
      {cancelLabel}
    </button>
    <button
      type="button"
      class={["btn", danger ? "btn-danger" : "btn-primary"]}
      onclick={() => onconfirm(withReason ? reason : undefined)}
      disabled={busy}
    >
      {busy ? "Memproses..." : confirmLabel}
    </button>
  {/snippet}
</Modal>

<style>
  .confirm-msg {
    font-size: var(--text-sm);
    color: var(--text-secondary);
    line-height: 1.5;
  }
</style>
