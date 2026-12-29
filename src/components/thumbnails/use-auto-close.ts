import { useEffect, useEffectEvent } from "react";

import { isPointed } from "@/lib/pointed";

/** How long to wait before looking again, while the pointer is on the cards. */
const RETRY = 1000;

/** Closes a card after `seconds`, but never while someone uses it. */
export function useAutoClose(
  seconds: number | null,
  busy: boolean,
  onClose: () => void,
) {
  const closeIfUnused = useEffectEvent(() => {
    if (busy || isPointed()) return false;
    onClose();
    return true;
  });

  useEffect(() => {
    if (seconds === null) return;
    let timer = setTimeout(check, seconds * 1000);
    function check() {
      if (!closeIfUnused()) timer = setTimeout(check, RETRY);
    }
    return () => clearTimeout(timer);
  }, [seconds]);
}
