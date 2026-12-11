<script lang="ts">
  import type { Snippet } from 'svelte'

  type Props = { tittel: string; antall: string; onny?: () => void; children: Snippet }
  let { tittel, antall, onny, children }: Props = $props()
</script>

<details class="bv-gruppe">
  <summary>
    <span class="bv-gruppe-tittel">{tittel}</span>
    <span class="bv-gruppe-antall">{antall}</span>
    {#if onny}
      <button
        type="button"
        class="k15-btn k15-btn-secondary"
        onclick={(e) => {
          e.preventDefault()
          onny()
        }}>+ Ny</button
      >
    {/if}
  </summary>
  <div class="bv-gruppe-innhold">
    {@render children()}
  </div>
</details>
