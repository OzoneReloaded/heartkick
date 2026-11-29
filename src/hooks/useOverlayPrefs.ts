/// Live preferences of the native overlay window, kept in sync with backend changes
/// (including those made from the overlay's own right-click menu).

import { useEffect, useState } from "preact/hooks";
import { api, onOverlayPrefs } from "../api";
import type { OverlayPrefs } from "../types";

export function useOverlayPrefs() {
  const [prefs, setPrefs] = useState<OverlayPrefs | null>(null);

  useEffect(() => {
    let alive = true;
    let unlisten: (() => void) | null = null;
    api
      .overlayPrefs()
      .then((p) => alive && setPrefs(p))
      .catch(() => {
        /* unsupported platform */
      });
    onOverlayPrefs((p) => alive && setPrefs(p)).then((u) => {
      if (alive) unlisten = u;
      else u();
    });
    return () => {
      alive = false;
      unlisten?.();
    };
  }, []);

  return prefs;
}
