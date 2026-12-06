<script lang="ts">
  import { toast } from "$lib/stores/toast.svelte";
  import Icon from "$lib/components/Icon.svelte";
</script>

{#if toast.items.length > 0}
  <div class="toast-stack" role="status" aria-live="polite">
    {#each toast.items as item (item.id)}
      <div class={["toast-item", `toast-${item.kind}`]}>
        <div class="toast-icon">
          {#if item.kind === "success"}
            <Icon name="check" size={16} />
          {:else if item.kind === "error"}
            <Icon name="alert" size={16} />
          {:else}
            <Icon name="cashier" size={16} />
          {/if}
        </div>
        <div class="toast-content">
          <div class="toast-title wrap-anywhere">{item.title}</div>
          {#if item.detail}
            <div class="toast-detail wrap-anywhere">{item.detail}</div>
          {/if}
        </div>
        <button
          type="button"
          class="toast-close"
          aria-label="Tutup notifikasi"
          onclick={() => toast.dismiss(item.id)}
        >
          <Icon name="close" size={14} />
        </button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .toast-stack {
    position: fixed;
    right: var(--space-4);
    bottom: var(--space-4);
    z-index: 80;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    max-width: 380px;
    width: calc(100vw - 32px);
    pointer-events: none;
  }

  .toast-item {
    pointer-events: auto;
    display: flex;
    align-items: flex-start;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border-radius: var(--radius-lg);
    background: var(--bg-surface);
    border: 1px solid var(--border-strong);
    box-shadow: var(--shadow-md);
    animation: toast-in 180ms var(--ease-out);
  }

  @keyframes toast-in {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  .toast-success {
    border-color: var(--success-border);
  }
  .toast-success .toast-icon {
    color: var(--success);
  }

  .toast-error {
    border-color: var(--danger-border);
  }
  .toast-error .toast-icon {
    color: var(--danger);
  }

  .toast-info .toast-icon {
    color: var(--accent);
  }

  .toast-icon {
    margin-top: 2px;
    flex-shrink: 0;
  }

  .toast-content {
    flex: 1;
    min-width: 0;
  }

  .toast-title {
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--text-primary);
  }

  .toast-detail {
    font-size: var(--text-xs);
    color: var(--text-secondary);
    margin-top: 2px;
  }

  .toast-close {
    background: transparent;
    border: none;
    color: var(--text-muted);
    padding: 2px;
    border-radius: var(--radius-sm);
    flex-shrink: 0;
  }

  .toast-close:hover {
    color: var(--text-primary);
    background: var(--bg-hover);
  }
</style>
