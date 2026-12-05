import type { CSSProperties } from "react";
import type { AccountTag } from "../lib/ipc";

const tagColor = (tag: AccountTag) => `rgb(${(tag.color ?? [107, 112, 128]).join(", ")})`;

/** Tints a profile card or account row with its tag colour, only when there is exactly one. */
export function tagWash(tags: AccountTag[], assigned: string[]): CSSProperties | undefined {
  const [only, ...others] = tags.filter((tag) => assigned.includes(tag.id));
  return only && !others.length ? ({ "--tag-wash": tagColor(only) } as CSSProperties) : undefined;
}

export function TagSigns({ tags }: { tags: AccountTag[] }) {
  return (
    <span
      className={`tag-signs ${tags.length ? "" : "is-empty"}`}
      aria-hidden="true"
    >
      {tags.length ? (
        tags.slice(0, 3).map((tag) => (
          <span
            key={tag.id}
            className="tag-sign"
            style={
              {
                "--tag-color": tagColor(tag),
              } as CSSProperties
            }
          />
        ))
      ) : (
        <span className="tag-sign" />
      )}
      {tags.length > 3 && <span className="tag-overflow">+{tags.length - 3}</span>}
    </span>
  );
}
