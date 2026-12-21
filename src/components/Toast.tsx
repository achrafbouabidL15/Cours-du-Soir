import { useEffect } from "react";
import { CheckCircle2, RotateCcw, X } from "lucide-react";

export interface ToastMessage {
  id: number;
  text: string;
  onUndo?: () => void;
}

interface ToastProps {
  toast: ToastMessage | null;
  undoLabel: string;
  closeLabel: string;
  onDismiss: () => void;
}

export function Toast({ toast, undoLabel, closeLabel, onDismiss }: ToastProps) {
  useEffect(() => {
    if (!toast) return;
    const timer = window.setTimeout(onDismiss, toast.onUndo ? 8000 : 4000);
    return () => window.clearTimeout(timer);
  }, [toast, onDismiss]);

  if (!toast) return null;

  return (
    <div className="toast" role="status" aria-live="polite">
      <CheckCircle2 size={20} className="toast-icon" aria-hidden="true" />
      <span className="toast-text">{toast.text}</span>
      {toast.onUndo && (
        <button
          type="button"
          className="toast-undo"
          onClick={() => {
            const fn = toast.onUndo;
            onDismiss();
            fn?.();
          }}
        >
          <RotateCcw size={16} aria-hidden="true" />
          <span>{undoLabel}</span>
        </button>
      )}
      <button
        type="button"
        className="icon-btn toast-close"
        onClick={onDismiss}
        aria-label={closeLabel}
      >
        <X size={18} />
      </button>
    </div>
  );
}
