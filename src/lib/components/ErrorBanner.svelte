<script lang="ts">
  interface Props {
    message: string;
    title?: string;
    variant?: "inline" | "empty";
    onretry?: () => void;
  }

  let { message, title, variant = "inline", onretry }: Props = $props();
</script>

{#if variant === "empty"}
  <div class="error-empty" role="alert">
    <div class="error-empty-copy">
      <p class="error-empty-title">{title ?? "Gagal memuat data."}</p>
      <p class="error-empty-desc wrap-anywhere">{message}</p>
    </div>
    {#if onretry}
      <button type="button" class="retry-btn retry-btn-empty" onclick={onretry}>
        Coba lagi
      </button>
    {/if}
  </div>
{:else}
  <div class="error-banner" role="alert">
    <div class="error-copy">
      {#if title}
        <p class="error-title">{title}</p>
      {/if}
      <span class="error-msg wrap-anywhere">{message}</span>
    </div>
    {#if onretry}
      <button type="button" class="retry-btn" onclick={onretry}>
        Coba lagi
      </button>
    {/if}
  </div>
{/if}

<style>
  .error-banner,
  .error-empty {
    --err-bg: var(--danger-soft);
    --err-ring: 0 0 0 0.5px var(--danger-border);
    --err-empty-bg: var(--bg-subtle);
    --err-empty-ring: none;
    --err-btn-bg: var(--bg-surface);
    --err-btn-hover: var(--bg-hover);
    --err-btn-shadow:
      0 1px 2px 0 color-mix(in srgb, var(--text-primary) 12%, transparent),
      0 0 0 1px color-mix(in srgb, var(--text-primary) 8%, transparent);
    --err-focus-ring: var(--text-muted);
  }

  :global(:root[data-theme="gelap"]) .error-banner,
  :global(:root[data-theme="malam"]) .error-banner,
  :global(:root[data-theme="gelap"]) .error-empty,
  :global(:root[data-theme="malam"]) .error-empty {
    --err-bg: color-mix(in srgb, var(--danger) 14%, var(--bg-surface));
    --err-empty-ring: 0 0 0 0.5px var(--border);
    --err-btn-bg: var(--bg-hover);
    --err-btn-hover: var(--bg-active);
    --err-btn-shadow:
      0 0 0 0.5px var(--border-strong),
      0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
  }

  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme])) .error-banner,
    :global(:root:not([data-theme])) .error-empty {
      --err-bg: color-mix(in srgb, var(--danger) 14%, var(--bg-surface));
      --err-empty-ring: 0 0 0 0.5px var(--border);
      --err-btn-bg: var(--bg-hover);
      --err-btn-hover: var(--bg-active);
      --err-btn-shadow:
        0 0 0 0.5px var(--border-strong),
        0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
    }
  }

  .error-banner {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border-radius: var(--radius-md);
    background: var(--err-bg);
    box-shadow: var(--err-ring);
    color: var(--danger);
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
  }

  .error-copy {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1 1 200px;
    min-width: 0;
  }

  .error-title {
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    color: var(--danger);
  }

  .error-msg {
    font-size: 13px;
    line-height: 20px;
  }

  .error-empty {
    padding: 44px var(--space-5);
    text-align: center;
    border-radius: var(--radius-md);
    background: var(--err-empty-bg);
    box-shadow: var(--err-empty-ring);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-3);
  }

  .error-empty-copy {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-1);
    max-width: 440px;
  }

  .error-empty-title {
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    color: var(--danger);
  }

  .error-empty-desc {
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    color: var(--text-secondary);
  }

  .retry-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-height: 32px;
    padding: 6px 12px;
    border: none;
    border-radius: var(--radius-sm);
    background: var(--err-btn-bg);
    color: var(--text-primary);
    box-shadow: var(--err-btn-shadow);
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    letter-spacing: -0.01em;
    white-space: nowrap;
    user-select: none;
    transition:
      transform 150ms var(--ease-out),
      background-color 150ms var(--ease-out);
  }

  .retry-btn-empty {
    min-height: 36px;
    padding: 8px 12px;
  }

  .retry-btn:active {
    transform: scale(0.97);
  }

  .retry-btn:focus-visible {
    outline: 2px solid var(--err-focus-ring);
    outline-offset: 2px;
  }

  @media (hover: hover) and (pointer: fine) {
    .retry-btn:hover {
      background: var(--err-btn-hover);
    }
  }

  @media (pointer: coarse) {
    .retry-btn {
      background: var(--err-btn-bg);
    }

    .retry-btn:active {
      background: var(--err-btn-hover);
    }
  }

  @media screen and (max-width: 47.99rem) {
    .error-banner,
    .error-title,
    .error-msg,
    .error-empty-title {
      font-size: 15px;
      line-height: 24px;
    }

    .error-empty-desc {
      font-size: 14px;
      line-height: 20px;
    }

    .retry-btn {
      min-height: 44px;
      font-size: 15px;
      width: 100%;
    }

    .retry-btn-empty {
      width: auto;
      min-width: 140px;
    }
  }
</style>
