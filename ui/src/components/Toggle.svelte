<script lang="ts">
  let {
    checked = $bindable(false),
    disabled = false,
    label,
    onchange,
  }: {
    checked?: boolean;
    disabled?: boolean;
    label?: string;
    onchange?: (checked: boolean) => void;
  } = $props();

  function toggle() {
    if (!disabled) {
      checked = !checked;
      onchange?.(checked);
    }
  }
</script>

<label class="toggle-wrapper" class:disabled>
  <button
    type="button"
    role="switch"
    aria-checked={checked}
    aria-label={label ?? 'Переключатель'}
    class="toggle-track"
    class:checked
    {disabled}
    onclick={toggle}
  >
    <span class="toggle-thumb" class:checked></span>
  </button>
  {#if label}
    <span class="toggle-label">{label}</span>
  {/if}
</label>

<style>
  .toggle-wrapper {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    user-select: none;
  }

  .toggle-wrapper.disabled {
    cursor: not-allowed;
    opacity: 0.45;
  }

  .toggle-track {
    position: relative;
    width: 36px;
    height: 20px;
    background-color: var(--bg-elevated);
    border: 1px solid var(--border-divider);
    border-radius: var(--radius-full);
    cursor: pointer;
    padding: 0;
    transition: background-color var(--duration-fast) var(--anim-ease),
                border-color var(--duration-fast) var(--anim-ease);
  }

  .toggle-track.checked {
    background-color: var(--color-accent);
    border-color: var(--color-accent);
  }

  .toggle-thumb {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 14px;
    height: 14px;
    background-color: #ffffff;
    border-radius: var(--radius-full);
    box-shadow: 0 1px 3px rgba(12, 28, 52, 0.24);
    transition: transform var(--duration-fast) var(--anim-ease);
  }

  .toggle-thumb.checked {
    transform: translateX(16px);
  }

  .toggle-label {
    font-size: var(--font-size-sm);
    color: var(--text-primary);
    font-weight: 500;
  }
</style>
