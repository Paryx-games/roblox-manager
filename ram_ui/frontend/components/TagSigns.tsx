import type { CSSProperties } from "react";
import type { AccountTag } from "../lib/ipc";

const tagColor = (tag: AccountTag) => `rgb(${(tag.color ?? [107, 112, 128]).join(", ")})`;

/** The colour that stands for an account's tags, only when there is exactly one. */
function singleTagColor(tags: AccountTag[], assigned: string[]) {
  const [only, ...others] = tags.filter((tag) => assigned.includes(tag.id));
  return only && !others.length ? tagColor(only) : undefined;
}

/** Tints a profile card or account row with its tag colour. */
export function tagWash(tags: AccountTag[], assigned: string[]): CSSProperties | undefined {
  const color = singleTagColor(tags, assigned);
  return color ? ({ "--tag-wash": color } as CSSProperties) : undefined;
}

/** Colours the primary account's avatar ring like its tag wash. */
export function primaryRing(tags: AccountTag[], assigned: string[]): CSSProperties | undefined {
  const color = singleTagColor(tags, assigned);
  return color ? ({ "--ring-color": color } as CSSProperties) : undefined;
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
