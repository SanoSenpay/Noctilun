<script lang="ts">
  let {
    width = '100%',
    height = '16px',
    borderRadius = 'var(--radius-sm)',
  }: {
    width?: string;
    height?: string;
    borderRadius?: string;
  } = $props();
</script>

<div
  class="skeleton"
  style="width: {width}; height: {height}; border-radius: {borderRadius};"
></div>

<style>
  .skeleton {
    background-color: var(--bg-input);
    position: relative;
    overflow: hidden;
    animation: pulse 1.8s ease-in-out infinite;
  }

  @keyframes pulse {
    0% { opacity: 0.8; }
    50% { opacity: 0.35; }
    100% { opacity: 0.8; }
  }
</style>
