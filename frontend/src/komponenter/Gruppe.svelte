<script lang="ts">
  import type { Snippet } from 'svelte'
  import Laast from './Laast.svelte'

  type Props = { tittel: string; antall: string; laast: boolean; onny: () => void; children: Snippet }
  let { tittel, antall, laast, onny, children }: Props = $props()
</script>

<details class="bv-gruppe">
  <summary>
    <span class="bv-gruppe-tittel">{tittel}</span>
    <span class="bv-gruppe-antall">{antall}</span>
    <Laast {laast}>
      <button
        type="button"
        class="k15-btn k15-btn-secondary"
        disabled={laast}
        onclick={(e) => {
          e.preventDefault()
          onny()
        }}>+ Ny</button
      >
    </Laast>
  </summary>
  <div class="bv-gruppe-innhold">
    {@render children()}
  </div>
</details>
