<script lang="ts">
  import { X, AlertTriangle, CheckCircle2, Info } from 'lucide-svelte';
  import { toast } from '../toast.svelte';
</script>

{#if toast.items.length > 0}
  <div
    class="fixed top-3 right-3 left-3 md:left-auto md:w-96 z-50 space-y-2 pointer-events-none safe-top"
    role="region"
    aria-label="Notifications"
  >
    {#each toast.items as item (item.id)}
      <div
        role="alert"
        class="pointer-events-auto border-3 border-black p-3 shadow-[4px_4px_0px_#000000] flex items-start gap-2.5 {item.kind === 'error'
          ? 'bg-[var(--accent-sub)]'
          : item.kind === 'success'
            ? 'bg-[var(--accent-add)]'
            : 'bg-[var(--accent-highlight)]'}"
      >
        {#if item.kind === 'error'}
          <AlertTriangle class="w-5 h-5 shrink-0 stroke-[2.5] mt-0.5" />
        {:else if item.kind === 'success'}
          <CheckCircle2 class="w-5 h-5 shrink-0 stroke-[2.5] mt-0.5" />
        {:else}
          <Info class="w-5 h-5 shrink-0 stroke-[2.5] mt-0.5" />
        {/if}
        <p class="text-xs sm:text-sm font-black flex-1 break-words">{item.message}</p>
        <button
          type="button"
          class="border-2 border-black bg-white p-1 shrink-0 cursor-pointer"
          aria-label="Dismiss notification"
          onclick={() => toast.dismiss(item.id)}
        >
          <X class="w-3.5 h-3.5 stroke-[2.5]" />
        </button>
      </div>
    {/each}
  </div>
{/if}
