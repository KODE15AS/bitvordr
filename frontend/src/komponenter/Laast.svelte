<script lang="ts" module>
  export const KUN_TAILSCALE = 'Handlinger i Bitvordr er bare tilgjengelige over Tailscale.'
</script>

<script lang="ts">
  import type { Snippet } from 'svelte'

  type Props = { laast: boolean; tips?: string; side?: 'venstre' | 'hoyre' | 'foran'; children: Snippet }
  let { laast, tips = KUN_TAILSCALE, side = 'hoyre', children }: Props = $props()
</script>

{#if laast}
  <!-- Knappene inni er grået ut. Klikket stoppes her, så det ikke åpner eller lukker en gruppe. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <span class="bv-laast bv-laast-{side}" data-tips={tips} onclick={(e) => e.preventDefault()}>{@render children()}</span>
{:else}
  {@render children()}
{/if}
