/**
 * Prototype stand-in for Fontface's TitleBar module, which the shared dialog imports. In Fontface,
 * DialogDragStrip keeps the macOS title bar draggable over a dialog's backdrop. The prototype runs
 * in a browser with no window to move, so the strip renders nothing. Stage 2 brings the real module
 * as Synapse's own title bar (D87), following Fontface's macOS pattern.
 */
export function DialogDragStrip() {
  return null;
}
