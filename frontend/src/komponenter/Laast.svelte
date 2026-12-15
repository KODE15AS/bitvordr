<script lang="ts" module>
  /** App setter denne: en funksjon som sier hvorfor handlingene er låst akkurat nå. */
  export const LAAST_GRUNN = 'laast-grunn'
</script>

<script lang="ts">
  import { getContext, type Snippet } from 'svelte'

  type Props = { laast: boolean; side?: 'venstre' | 'hoyre' | 'foran'; children: Snippet }
  let { laast, side = 'hoyre', children }: Props = $props()
  const grunn = getContext<() => string>(LAAST_GRUNN)
</script>

{#if laast}
  <!-- Knappene inni er grået ut, og hover viser hvorfor. Klikket stoppes her, så det ikke åpner eller lukker en gruppe. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <span class="bv-laast bv-laast-{side}" data-tips={grunn()} onclick={(e) => e.preventDefault()}>{@render children()}</span>
{:else}
  {@render children()}
{/if}
