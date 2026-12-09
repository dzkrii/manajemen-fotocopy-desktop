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
      <div class="toast-content">
        <span class="toast-title wrap-anywhere">{item.title}</span>
        {#if item.detail}
          <span class="toast-detail wrap-anywhere">{item.detail}</span>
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
    --toast-shadow:
      0 1px 2px 0 color-mix(in srgb, var(--text-primary) 12%, transparent),
      0 4px 8px -4px color-mix(in srgb, var(--text-primary) 16%, transparent);
    --toast-focus-ring: var(--text-muted);

    position: fixed;
    left: 50%;
    bottom: 24px;
    transform: translateX(-50%);
    z-index: 120;
    display: flex;
    flex-direction: column;
    align-items: center;
    max-width: calc(100vw - 32px);
    pointer-events: none;
  }

  :global(:root[data-theme="gelap"]) .toast-stack,
  :global(:root[data-theme="malam"]) .toast-stack {
    --toast-shadow:
      0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent),
      0 4px 8px -4px color-mix(in srgb, var(--backdrop) 85%, transparent);
  }

  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme])) .toast-stack {
      --toast-shadow:
        0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent),
        0 4px 8px -4px color-mix(in srgb, var(--backdrop) 85%, transparent);
    }
  }

  .toast-item {
    --toast-bg: var(--bg-surface);
    --toast-edge: var(--border-strong);
    --toast-fg: var(--text-primary);

    pointer-events: auto;
    display: inline-flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    min-height: 48px;
    max-width: min(560px, calc(100vw - 32px));
    padding: 10px 12px 10px 20px;
    border-radius: var(--radius-full);
    background: var(--toast-bg);
    color: var(--toast-fg);
    box-shadow: 0 0 0 0.5px var(--toast-edge), var(--toast-shadow);
    animation: toast-fade 180ms var(--ease-out);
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
      transform: translateY(12px) scale(0.97);
    }
    to {
      opacity: 1;
      transform: translateY(0) scale(1);
    }
  }

  @media (prefers-reduced-motion: no-preference) {
    .toast-item {
      animation: toast-in 200ms var(--ease-out);
    }
  }

  .toast-success {
    --toast-bg: var(--success-soft);
    --toast-edge: var(--success-border);
    --toast-fg: var(--success);
  }

  .toast-error {
    --toast-bg: var(--danger-soft);
    --toast-edge: var(--danger-border);
    --toast-fg: var(--danger);
  }

  .toast-info {
    --toast-bg: var(--accent-soft);
    --toast-edge: var(--accent-border);
    --toast-fg: var(--accent);
  }

  :global(:root[data-theme="gelap"]) .toast-success,
  :global(:root[data-theme="malam"]) .toast-success {
    --toast-bg: color-mix(in srgb, var(--success) 16%, var(--bg-surface));
  }

  :global(:root[data-theme="gelap"]) .toast-error,
  :global(:root[data-theme="malam"]) .toast-error {
    --toast-bg: color-mix(in srgb, var(--danger) 16%, var(--bg-surface));
  }

  :global(:root[data-theme="gelap"]) .toast-info,
  :global(:root[data-theme="malam"]) .toast-info {
    --toast-bg: color-mix(in srgb, var(--accent) 16%, var(--bg-surface));
  }

  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme])) .toast-success {
      --toast-bg: color-mix(in srgb, var(--success) 16%, var(--bg-surface));
    }
    :global(:root:not([data-theme])) .toast-error {
      --toast-bg: color-mix(in srgb, var(--danger) 16%, var(--bg-surface));
    }
    :global(:root:not([data-theme])) .toast-info {
      --toast-bg: color-mix(in srgb, var(--accent) 16%, var(--bg-surface));
    }
  }

  .toast-content {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .toast-title {
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    color: var(--toast-fg);
  }

  .toast-detail {
    font-size: 12px;
    font-weight: 500;
    line-height: 16px;
    color: var(--toast-fg);
    opacity: 0.85;
  }

  .toast-close {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border: none;
    border-radius: var(--radius-full);
    background: transparent;
    color: var(--toast-fg);
    opacity: 0.78;
    flex-shrink: 0;
    transition:
      background-color 150ms var(--ease-out),
      opacity 150ms var(--ease-out),
      transform 150ms var(--ease-out);
  }

  .toast-close:active {
    transform: scale(0.92);
  }

  .toast-close:focus-visible {
    outline: 2px solid var(--toast-focus-ring);
    outline-offset: 2px;
    opacity: 1;
  }

  @media (hover: hover) and (pointer: fine) {
    .toast-close:hover {
      opacity: 1;
      background: color-mix(in srgb, var(--toast-fg) 12%, transparent);
    }
  }

  @media (pointer: coarse) {
    .toast-close::after {
      content: "";
      position: absolute;
      left: 50%;
      top: 50%;
      width: max(100%, 44px);
      height: max(100%, 44px);
      transform: translate(-50%, -50%);
    }
  }

  @media screen and (max-width: 47.99rem) {
    .toast-stack {
      bottom: max(12px, env(safe-area-inset-bottom));
      max-width: calc(100vw - 40px);
    }

    .toast-item {
      max-width: calc(100vw - 40px);
      padding: 10px 12px 10px 18px;
    }

    .toast-title {
      font-size: 15px;
      line-height: 22px;
    }

    .toast-detail {
      font-size: 14px;
      line-height: 20px;
    }
  }
</style>
