import { useEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Icon } from "./Icon";
import { useCopyFeedback } from "./Feedback";

export type ToastKind = "info" | "success" | "warning" | "error";
export type ToastDuration = "short" | "standard" | "long";

export type ToastItem = {
  id: number;
  /** Omit it when the message says everything on its own. */
  title?: string;
  message: string;
  kind: ToastKind;
  duration: ToastDuration;
};

const DURATION_MS: Record<ToastDuration, number> = {
  short: 3000,
  standard: 5000,
  long: 8000,
};

export function notificationText(title: string | undefined, message: string) {
  return title ? `${title}\n${message}` : message;
}

/** Copies a notification and reports whether the clipboard took it. */
export function useNotificationCopy(text: string) {
  const [copied, run] = useCopyFeedback();
  const [failed, setFailed] = useState(false);
  const copy = () => void run(async () => {
    try {
      await navigator.clipboard.writeText(text);
      setFailed(false);
      return true;
    } catch {
      setFailed(true);
      return false;
    }
  });
  return { copied, status: copied ? "Copied!" : failed ? "Copy failed" : "", copy };
}

/** Appends to a stack, replacing an identical notification and keeping only the newest few. */
export function addNotice(current: ToastItem[], next: ToastItem) {
  return [...current.filter(item => item.kind !== next.kind || item.title !== next.title || item.message !== next.message), next].slice(-3);
}

export function notificationReadingTime(text: string, minimum: number) {
  const wordCount = text.trim().split(/\s+/).length;
  return Math.max(minimum, Math.min(20000, 1500 + wordCount * 220));
}

function notificationDuration(item: ToastItem) {
  return notificationReadingTime(`${item.title ?? ""} ${item.message}`, DURATION_MS[item.duration]);
}

export function kindIcon(kind: ToastKind) {
  const icons: Record<ToastKind, string> = {
    success: "check",
    info: "info-mark",
    warning: "triangle-alert",
    error: "octagon-alert",
  };
  return icons[kind];
}

export function ToastStack({ children, className = "" }: { children: ReactNode; className?: string }) {
  return createPortal(
    <div className={`toast-stack ${className}`} aria-live="polite" aria-label="Notifications">
      {children}
    </div>,
    document.body,
  );
}

export function Toast({
  item,
  onDismiss,
  placement = "viewport",
}: {
  item: ToastItem;
  onDismiss: () => void;
  placement?: "viewport" | "stack";
}) {
  const [exiting, setExiting] = useState(false);
  const [hovered, setHovered] = useState(false);
  const [focused, setFocused] = useState(false);
  const paused = hovered || focused;
  const { copied, status, copy } = useNotificationCopy(notificationText(item.title, item.message));
  const remainingRef = useRef({ id: item.id, duration: notificationDuration(item) });
  const dismissRef = useRef(onDismiss);
  dismissRef.current = onDismiss;

  useEffect(() => {
    setExiting(false);
    if (remainingRef.current.id !== item.id) remainingRef.current = { id: item.id, duration: notificationDuration(item) };
    if (paused) return;
    const started = performance.now();
    const duration = remainingRef.current.duration;
    const exitTimeout = window.setTimeout(() => setExiting(true), duration);
    const dismissTimeout = window.setTimeout(
      () => dismissRef.current(),
      duration + 300,
    );
    return () => {
      window.clearTimeout(exitTimeout);
      window.clearTimeout(dismissTimeout);
      remainingRef.current.duration = Math.max(0, duration - (performance.now() - started));
    };
  }, [item.id, item.duration, paused]);

  const notification = (
    <div
      className={`toast toast-${item.kind} toast-duration-${item.duration} ${
        exiting ? "is-exiting" : ""
      }`}
      role={item.kind === "error" ? "alert" : "status"}
      onPointerEnter={() => setHovered(true)}
      onPointerLeave={() => setHovered(false)}
      onFocus={() => setFocused(true)}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) setFocused(false);
      }}
    >
      <span className="toast-icon">
        <Icon name={copied ? "check" : kindIcon(item.kind)} tone="current-color" />
      </span>
      <button className="toast-copy" type="button" data-tip={copied ? undefined : status || "Click to copy"} onClick={copy}>
        {item.title && <strong>{item.title}</strong>}
        <span className="toast-message">{item.message}</span>
      </button>
      <span className="sr-only" role="status">{status}</span>
      <button
        className="toast-dismiss"
        type="button"
        aria-label="Dismiss notification"
        onClick={onDismiss}
      >
        <Icon name="close" tone="current-color" />
      </button>
    </div>
  );
  return placement === "stack" ? notification : <ToastStack>{notification}</ToastStack>;
}
