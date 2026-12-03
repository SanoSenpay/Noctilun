<script lang="ts">
  import { resolveAvatarUrl, getAvatarSvg } from '../lib/avatars';

  let {
    name = '',
    src,
    size = 32,
    online = false,
  }: {
    name?: string;
    src?: string;
    size?: number;
    online?: boolean;
  } = $props();

  let imgFailed = $state(false);

  $effect(() => {
    void src;
    void name;
    imgFailed = false;
  });

  const effectiveSrc = $derived(
    imgFailed ? getAvatarSvg(name) : resolveAvatarUrl(name, src)
  );

  function handleImgError() {
    imgFailed = true;
  }
</script>

<div
  class="avatar-wrapper"
  style="width: {size}px; height: {size}px;"
>
  <img
    src={effectiveSrc}
    alt={name}
    class="avatar-img"
    onerror={handleImgError}
  />

  {#if online}
    <span class="status-indicator"></span>
  {/if}
</div>

<style>
  .avatar-wrapper {
    position: relative;
    border-radius: var(--radius-full);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    overflow: hidden;
    user-select: none;
    -webkit-user-select: none;
  }

  .avatar-img {
    width: 100%;
    height: 100%;
    border-radius: var(--radius-full);
    object-fit: cover;
    display: block;
  }

  .status-indicator {
    position: absolute;
    bottom: 0;
    right: 0;
    width: 25%;
    height: 25%;
    min-width: 8px;
    min-height: 8px;
    background-color: var(--color-success);
    border: 2px solid var(--bg-card);
    border-radius: var(--radius-full);
  }
</style>
