<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "$lib/components/Icon.svelte";

  interface Props {
    open: boolean;
    title: string;
    onclose: () => void;
    width?: string;
    children: Snippet;
    footer?: Snippet;
  }

  let { open, title, onclose, width = "560px", children, footer }: Props = $props();
  let dialogEl = $state<HTMLDivElement | null>(null);

  $effect(() => {
    if (!open) return;
    const handleKeydown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        onclose();
      }
    };
    window.addEventListener("keydown", handleKeydown);
    // Move focus into modal on open
    queueMicrotask(() => {
      const firstInput = dialogEl?.querySelector<HTMLElement>(
        "input:not([disabled]), select:not([disabled]), textarea:not([disabled]), button:not([disabled])",
      );
      firstInput?.focus();
    });
    return () => window.removeEventListener("keydown", handleKeydown);
  });
</script>

{#if open}
  <div
    class="modal-backdrop"
    role="presentation"
    onclick={(e) => {
      if (e.target === e.currentTarget) onclose();
    }}
  >
    <div
      bind:this={dialogEl}
      class="modal-panel"
      role="dialog"
      aria-modal="true"
      aria-label={title}
      style:max-width={width}
    >
      <div class="modal-header">
        <h2 class="modal-title wrap-anywhere">{title}</h2>
        <button
          type="button"
          class="btn btn-ghost btn-sm icon-close"
          aria-label="Tutup dialog"
          onclick={onclose}
        >
          <Icon name="close" size={16} />
        </button>
      </div>
      <div class="modal-body">
        {@render children()}
      </div>
      {#if footer}
        <div class="modal-footer">
          {@render footer()}
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: rgba(15, 23, 42, 0.48);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--space-4);
  }

  .modal-panel {
    width: 100%;
    max-height: calc(100vh - 32px);
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-md);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    transform-origin: center;
    animation: modal-enter 160ms var(--ease-out);
  }

  @keyframes modal-enter {
    from {
      opacity: 0;
      transform: scale(0.96);
    }
    to {
      opacity: 1;
      transform: scale(1);
    }
  }

  .modal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    padding: var(--space-4) var(--space-5);
    border-bottom: 1px solid var(--border);
  }

  .modal-title {
    font-size: var(--text-lg);
    font-weight: 700;
    min-width: 0;
  }

  .icon-close {
    flex-shrink: 0;
  }

  .modal-body {
    padding: var(--space-5);
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .modal-footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    flex-wrap: wrap;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-5);
    border-top: 1px solid var(--border);
    background: var(--bg-subtle);
  }
</style>
