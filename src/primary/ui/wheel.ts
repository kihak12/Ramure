// What a wheel event is: a notch of a mouse wheel, or the small steps of a touchpad.

/** The parts of a wheel event read here; `wheelDeltaY`, older than the standard, is in Chromium
 *  (WebView2) and WebKit both. */
export interface WheelLike {
  deltaMode: number;
  wheelDeltaY?: number;
}

/**
 * A notch of a mouse wheel: a delta in lines or in pages, or one whose older `wheelDeltaY` counts
 * whole notches, 120 each. A touchpad gives pixels in parts of a notch, which already glide; a
 * wheel that spins freely does too, and is taken as a touchpad.
 */
export function isNotch(e: WheelLike): boolean {
  if (e.deltaMode !== 0) return true;
  const notches = (e.wheelDeltaY ?? 0) / 120;
  return notches !== 0 && Number.isInteger(notches);
}
