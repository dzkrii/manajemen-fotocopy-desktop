<script lang="ts">
  import Icon from "$lib/components/Icon.svelte";

  interface Props {
    message: string;
    onretry?: () => void;
  }

  let { message, onretry }: Props = $props();
</script>

<div class="error-banner" role="alert">
  <div class="error-left">
    <Icon name="alert" size={18} />
    <span class="wrap-anywhere">{message}</span>
  </div>
  {#if onretry}
    <button type="button" class="btn btn-secondary btn-sm" onclick={onretry}>
      Coba Lagi
    </button>
  {/if}
</div>

<style>
  .error-banner {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border-radius: var(--radius-md);
    background: var(--danger-soft);
    border: 1px solid var(--danger-border);
    color: var(--danger);
    font-size: var(--text-sm);
    font-weight: 500;
  }

  .error-left {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex: 1 1 200px;
    min-width: 0;
  }
</style>
