<script lang="ts">
  interface Props {
    provider: "ytm" | "spotify";
    size?: number;
  }

  let { provider, size = 18 }: Props = $props();
</script>

{#if provider === "ytm"}
  <svg
    viewBox="0 0 24 24"
    width={size}
    height={size}
    aria-hidden="true"
    style="flex-shrink: 0; display: inline-block; vertical-align: middle;"
  >
    <circle cx="12" cy="12" r="11" fill="#FF0000" />
    <circle cx="12" cy="12" r="6.8" fill="none" stroke="#FFFFFF" stroke-width="1.4" />
    <polygon points="10.2,8.8 15.8,12 10.2,15.2" fill="#FFFFFF" />
  </svg>
{:else}
  <svg
    viewBox="0 0 24 24"
    width={size}
    height={size}
    aria-hidden="true"
    style="flex-shrink: 0; display: inline-block; vertical-align: middle;"
  >
    <circle cx="12" cy="12" r="11" fill="#1DB954" />
    <path
      d="M6.8 9.6c3.4-1.0 7.6-.8 10.7.9"
      fill="none"
      stroke="#111111"
      stroke-width="1.85"
      stroke-linecap="round"
    />
    <path
      d="M7.7 12.7c2.8-.8 6.3-.6 8.9.8"
      fill="none"
      stroke="#111111"
      stroke-width="1.65"
      stroke-linecap="round"
    />
    <path
      d="M8.6 15.6c2.2-.6 4.9-.4 7 .6"
      fill="none"
      stroke="#111111"
      stroke-width="1.45"
      stroke-linecap="round"
    />
  </svg>
{/if}
