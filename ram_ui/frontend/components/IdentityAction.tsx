import type { ReactNode } from "react";
import { CopyGlyph, useCopyFeedback } from "./Feedback";
import { Icon } from "./Icon";

type IdentityActionProps = {
  children: ReactNode;
  label: string;
  className?: string;
  /** Puts the icon before the text, so right-aligned values stay flush with the edge. */
  iconFirst?: boolean;
} & (
  | { icon: string; onClick: () => void; onCopy?: never }
  | { icon?: never; onClick?: never; onCopy: () => Promise<boolean> }
);

/** Identity text that is itself the control, with its action icon kept on the same line. */
export function IdentityAction({ children, label, icon, onClick, onCopy, className = "", iconFirst = false }: IdentityActionProps) {
  const [copied, run] = useCopyFeedback();
  const mark = onCopy ? <CopyGlyph copied={copied} /> : <Icon name={icon!} />;
  return (
    <button type="button" className={`identity-action ${copied ? "is-copied" : ""} ${className}`.trim()} aria-label={label} data-tip={copied ? undefined : label} onClick={onCopy ? () => void run(onCopy) : onClick}>
      {iconFirst && mark}
      <span className="identity-action-text">{children}</span>
      {!iconFirst && mark}
      <span className="sr-only" role="status">{copied ? "Copied!" : ""}</span>
    </button>
  );
}
