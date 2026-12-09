<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    title: string;
    description?: string;
    action?: Snippet;
  }

  let { title, description, action }: Props = $props();
</script>

<div class="empty-state">
  <p class="empty-title">{title}</p>
  {#if description}
    <p class="empty-desc">{description}</p>
  {/if}
  {#if action}
    <div class="empty-action">
      {@render action()}
    </div>
  {/if}
</div>

<style>
  .empty-state {
    padding: var(--space-8) var(--space-5);
    text-align: center;
    border: 1px dashed var(--border-strong);
    border-radius: var(--radius-lg);
    background: var(--bg-subtle);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-2);
  }

  .empty-title {
    font-size: var(--text-base);
    font-weight: 600;
    line-height: 1.3;
    text-wrap: balance;
    color: var(--text-primary);
  }

  .empty-desc {
    font-size: var(--text-sm);
    line-height: 1.5;
    text-wrap: pretty;
    color: var(--text-secondary);
    max-width: 420px;
  }

  .empty-action {
    margin-top: var(--space-2);
  }
</style>
