"use client";

/** A problem with the current setup step, pinned to the bottom of the screen until it is fixed or dismissed. */
export function SetupToast({ message, onDismiss }: { message: string; onDismiss: () => void }) {
  return (
    <div className="setup-toast" role="alert">
      <span className="setup-toast-icon" aria-hidden="true">!</span>
      <p>{message}</p>
      <button type="button" aria-label="Dismiss" onClick={onDismiss}>×</button>
    </div>
  );
}
