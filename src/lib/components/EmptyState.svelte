<script lang="ts">
  import type { ComponentProps, Snippet } from "svelte";
  import Icon from "$lib/components/Icon.svelte";

  type IconName = ComponentProps<typeof Icon>["name"];

  interface Props {
    title: string;
    description?: string;
    icon?: IconName;
    action?: Snippet;
  }

  let { title, description, icon = "inbox", action }: Props = $props();
</script>

<div class="empty-state">
  <span class="empty-icon" aria-hidden="true">
    <Icon name={icon} size={18} />
  </span>
  <div class="empty-copy">
    <p class="empty-title">{title}</p>
    {#if description}
      <p class="empty-desc">{description}</p>
    {/if}
  </div>
  {#if action}
    <div class="empty-action">
      {@render action()}
    </div>
  {/if}
</div>

<style>
  .empty-state {
    --empty-bg: var(--bg-subtle);
    --empty-radius: var(--radius-md);
    --empty-ring: none;
    --empty-title-color: var(--text-secondary);
    --empty-desc-color: var(--text-muted);
    --empty-btn-shadow:
      0 1px 2px 0 color-mix(in srgb, var(--text-primary) 12%, transparent),
      0 0 0 1px color-mix(in srgb, var(--text-primary) 8%, transparent);
    --empty-primary-shadow: 0 0 0 1px var(--empty-bg);
    --empty-focus-ring: var(--text-muted);

    padding: 44px var(--space-5);
    text-align: center;
    border: none;
    border-radius: var(--empty-radius);
    background: var(--empty-bg);
    box-shadow: var(--empty-ring);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-3);
  }

  :global(:root[data-theme="gelap"]) .empty-state,
  :global(:root[data-theme="malam"]) .empty-state {
    --empty-ring: 0 0 0 0.5px var(--border);
    --empty-btn-shadow:
      0 0 0 0.5px var(--border-strong),
      0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
    --empty-primary-shadow:
      0 0 0 0.5px var(--accent-solid),
      0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
  }

  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme])) .empty-state {
      --empty-ring: 0 0 0 0.5px var(--border);
      --empty-btn-shadow:
        0 0 0 0.5px var(--border-strong),
        0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
      --empty-primary-shadow:
        0 0 0 0.5px var(--accent-solid),
        0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
    }
  }

  .empty-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--empty-desc-color);
  }

  .empty-copy {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-1);
    max-width: 440px;
  }

  .empty-title {
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    text-wrap: balance;
    color: var(--empty-title-color);
  }

  .empty-desc {
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    text-wrap: pretty;
    color: var(--empty-desc-color);
  }

  .empty-action {
    margin-top: var(--space-1);
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: var(--space-2);
  }

  .empty-action :global(.btn) {
    min-height: 36px;
    padding: 8px 12px;
    border: none;
    border-radius: var(--radius-sm);
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    letter-spacing: -0.01em;
    transition:
      transform 150ms var(--ease-out),
      background-color 150ms var(--ease-out),
      color 150ms var(--ease-out);
  }

  .empty-action :global(.btn:active:not(:disabled)) {
    transform: scale(0.97);
  }

  .empty-action :global(.btn:focus-visible) {
    outline: 2px solid var(--empty-focus-ring);
    outline-offset: 2px;
  }

  .empty-action :global(.btn-secondary) {
    background: var(--bg-surface);
    color: var(--text-primary);
    box-shadow: var(--empty-btn-shadow);
  }

  :global(:root[data-theme="gelap"]) .empty-action :global(.btn-secondary),
  :global(:root[data-theme="malam"]) .empty-action :global(.btn-secondary) {
    background: var(--bg-hover);
  }

  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme])) .empty-action :global(.btn-secondary) {
      background: var(--bg-hover);
    }
  }

  @media (hover: hover) and (pointer: fine) {
    .empty-action :global(.btn-secondary:hover:not(:disabled)) {
      background: var(--bg-hover);
    }

    :global(:root[data-theme="gelap"]) .empty-action :global(.btn-secondary:hover:not(:disabled)),
    :global(:root[data-theme="malam"]) .empty-action :global(.btn-secondary:hover:not(:disabled)) {
      background: var(--bg-active);
    }
  }

  .empty-action :global(.btn-primary) {
    background: var(--accent-solid);
    color: var(--accent-contrast);
    box-shadow: var(--empty-primary-shadow);
  }

  @media (hover: hover) and (pointer: fine) {
    .empty-action :global(.btn-primary:hover:not(:disabled)) {
      background: var(--accent-solid-hover);
    }
  }

  @media screen and (max-width: 47.99rem) {
    .empty-icon :global(svg) {
      width: 24px;
      height: 24px;
    }

    .empty-title {
      font-size: 15px;
      line-height: 24px;
    }

    .empty-desc {
      font-size: 14px;
      line-height: 20px;
    }

    .empty-action :global(.btn) {
      min-height: 44px;
      font-size: 15px;
    }
  }
</style>
