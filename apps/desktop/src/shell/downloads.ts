let receive: ((source: HTMLElement) => Promise<void>) | undefined

/** The title bar says how things fly to its indicator. */
export function setDownloadTarget(target: typeof receive): void {
  receive = target
}

/** Sends the icon of what is being installed to the title bar. */
export function flyToDownloads(source: Element | null | undefined): void {
  if (source instanceof HTMLElement) void receive?.(source)
}
