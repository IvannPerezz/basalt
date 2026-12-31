<!-- The name drawn with the letters of the logo. -->
<template>
  <svg viewBox="-4 -4 335 70" role="img" aria-label="Basalt">
    <defs>
      <linearGradient id="wordmark" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="62">
        <stop stop-color="#ffb072" />
        <stop offset="1" stop-color="#ff6a1a" />
      </linearGradient>
    </defs>
    <path transform="translate(0 0)" d="M0 0H32L47 10V23L39 31L47 39V52L32 62H0ZM15 14V24H28L33 20.5V17.5L28 14ZM15 38V48H28L33 44.5V41.5L28 38Z" />
    <path transform="translate(56 0)" d="M0 62V10L15 0H34L49 10V62H34V45H15V62ZM15 31H34V17.5L29 14H20L15 17.5Z" />
    <path transform="translate(114 0)" d="M15 0H46V14H20L15 17.5V21L20 24.5H32L47 34.5V52L32 62H1V48H27L32 44.5V41.5L27 38H15L0 28V10Z" />
    <path transform="translate(170 0)" d="M0 62V10L15 0H34L49 10V62H34V45H15V62ZM15 31H34V17.5L29 14H20L15 17.5Z" />
    <path transform="translate(228 0)" d="M0 0H15V48H43V62H15L0 52Z" />
    <path transform="translate(280 0)" d="M0 0H47V14H31V62H16V14H0Z" />
  </svg>
</template>

<style scoped>
path {
  fill: var(--text-strong);
  fill-rule: evenodd;
  stroke: var(--text-strong);
  stroke-width: 3;
  stroke-linejoin: round;
}
path:first-of-type {
  fill: url('#wordmark');
  stroke: url('#wordmark');
}
</style>
