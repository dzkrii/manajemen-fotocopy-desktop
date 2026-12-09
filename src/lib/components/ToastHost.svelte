<script lang="ts">
  import { toast } from "$lib/stores/toast.svelte";
  import Icon from "$lib/components/Icon.svelte";
</script>

<div class="toast-stack" data-toast-host role="status" aria-live="polite" aria-atomic="false">
  {#each toast.items as item (item.id)}
    <div
      class={["toast-item", `toast-${item.kind}`]}
      role="group"
      aria-label={item.title}
      onmouseenter={() => toast.pause(item.id)}
      onmouseleave={() => toast.resume(item.id)}
      onfocusin={() => toast.pause(item.id)}
      onfocusout={(e) => {
        const next = e.relatedTarget as Node | null;
        if (!next || !e.currentTarget.contains(next)) {
          toast.resume(item.id);
        }
      }}
    >
      <div class="toast-icon" aria-hidden="true">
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
        aria-label={`Tutup notifikasi: ${item.title}`}
        onclick={() => toast.dismiss(item.id)}
      >
        <Icon name="close" size={14} />
      </button>
    </div>
  {/each}
</div>

<style>
  .toast-stack {
    position: fixed;
    inset-inline-end: var(--space-4);
    inset-block-end: var(--space-4);
    z-index: 80;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    width: min(380px, calc(100% - 32px));
    max-height: calc(100dvh - 32px);
    overflow-y: auto;
    overscroll-behavior: contain;
    pointer-events: none;
  }

  .toast-item {
    pointer-events: auto;
    display: flex;
    align-items: flex-start;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-3) var(--space-3) var(--space-4);
    border-radius: var(--radius-lg);
    background: var(--bg-surface);
    border: 1px solid var(--border-strong);
    box-shadow: var(--shadow-md);
    animation: toast-fade 150ms var(--ease-out);
  }

  @keyframes toast-fade {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }

  @keyframes toast-in {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  @media (prefers-reduced-motion: no-preference) {
    .toast-item {
      animation: toast-in 180ms var(--ease-out);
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
    line-height: 1.35;
    color: var(--text-primary);
  }

  .toast-detail {
    font-size: var(--text-xs);
    line-height: 1.45;
    color: var(--text-secondary);
    margin-top: 2px;
  }

  .toast-close {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 28px;
    min-height: 28px;
    background: transparent;
    border: none;
    color: var(--text-muted);
    padding: 4px;
    border-radius: var(--radius-sm);
    flex-shrink: 0;
    transition:
      background-color 120ms var(--ease-out),
      color 120ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .toast-close:hover {
      color: var(--text-primary);
      background: var(--bg-hover);
    }
  }
</style>
