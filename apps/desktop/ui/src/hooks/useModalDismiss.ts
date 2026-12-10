import { useEffect, useRef, type MouseEvent } from "react";

export function useModalDismiss(open: boolean, onClose: () => void) {
  const pointerDownOnBackdrop = useRef(false);
  const previousFocusRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (open) {
      previousFocusRef.current =
        document.activeElement instanceof HTMLElement ? document.activeElement : null;
      return;
    }

    const prev = previousFocusRef.current;
    previousFocusRef.current = null;
    if (prev && prev.isConnected) {
      prev.focus();
    }
  }, [open]);

  const onBackdropMouseDown = (e: MouseEvent<HTMLElement>) => {
    pointerDownOnBackdrop.current = e.target === e.currentTarget;
  };

  const onBackdropClick = (e: MouseEvent<HTMLElement>) => {
    const shouldClose =
      e.target === e.currentTarget && pointerDownOnBackdrop.current;
    pointerDownOnBackdrop.current = false;
    if (shouldClose) {
      onClose();
    }
  };

  return {
    onBackdropMouseDown,
    onBackdropClick,
  };
}
