import { useRef, type KeyboardEvent } from "react";

interface NativeImeFields {
  isComposing?: boolean;
  keyCode?: number;
}

export interface ImeGuard {
  compositionProps: {
    onCompositionStart: () => void;
    onCompositionEnd: () => void;
  };
  isImeKeyEvent: (e: KeyboardEvent<HTMLElement>) => boolean;
}

/**
 * Tracks IME composition so Enter pressed to confirm a conversion candidate is never
 * treated as a send. Three independent signals are checked because engines disagree on
 * event ordering: the composition start/end pair, `isComposing`, and legacy keyCode 229.
 */
export function useImeGuard(): ImeGuard {
  const composingRef = useRef(false);

  return {
    compositionProps: {
      onCompositionStart: () => {
        composingRef.current = true;
      },
      onCompositionEnd: () => {
        composingRef.current = false;
      },
    },
    isImeKeyEvent: (e) => {
      const native = e.nativeEvent as unknown as NativeImeFields;
      return (
        composingRef.current ||
        Boolean(native?.isComposing) ||
        e.keyCode === 229 ||
        native?.keyCode === 229
      );
    },
  };
}
