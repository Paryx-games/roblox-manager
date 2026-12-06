import { createContext, useCallback, useContext, useEffect, useId, useRef, useState, type ReactNode } from "react";
import type { ContentAuthor, ContentPage, ContentReaction, RichContent, RichNode } from "../lib/ipc";
import { Icon } from "./Icon";
import { LoadingSkeleton } from "./LoadingSkeleton";

type Busy = "first" | "refresh" | "more" | null;

export function errorText(reason: unknown) {
  return typeof reason === "string" ? reason : "This content could not be loaded. Try again.";
}

type RefreshTarget = { run: () => void; busy: boolean };
type Register = (id: string, target: RefreshTarget | null) => void;

export const RefreshScope = createContext<Register | null>(null);

/** Collects what is on screen in a tab, so the group header has a single Refresh. */
export function useRefreshRegistry() {
  const targets = useRef(new Map<string, RefreshTarget>());
  const [busy, setBusy] = useState(false);
  const register = useCallback<Register>((id, target) => {
    if (target) targets.current.set(id, target);
    else targets.current.delete(id);
    setBusy([...targets.current.values()].some(item => item.busy));
  }, []);
  const refreshAll = useCallback(() => targets.current.forEach(item => item.run()), []);
  return { register, refreshAll, busy };
}

export function useRefreshTarget(run: () => void, busy: boolean, enabled = true) {
  const register = useContext(RefreshScope);
  const id = useId();
  const latest = useRef(run);
  latest.current = run;
  useEffect(() => {
    if (!register || !enabled) return;
    register(id, { run: () => latest.current(), busy });
    return () => register(id, null);
  }, [register, id, busy, enabled]);
}

/**
 * A cursor-paged community list. Mount one per account and source, so a late
 * response can never land in a different community's list.
 */
export function useFeed<T extends { id: string }>(load: (cursor: string | null) => Promise<ContentPage<T>>) {
  const loader = useRef(load);
  loader.current = load;
  const [items, setItems] = useState<T[] | null>(null);
  const [cursor, setCursor] = useState<string | null>(null);
  const [warning, setWarning] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<Busy>("first");
  // counts successful (re)loads, so children can drop state tied to older data
  const [generation, setGeneration] = useState(0);
  const request = useRef(0);
  const pending = useRef(false);
  const failed = useRef<{ kind: Exclude<Busy, null>; from: string | null }>({ kind: "first", from: null });

  const run = useCallback(async (kind: Exclude<Busy, null>, from: string | null) => {
    if (pending.current) return;
    pending.current = true;
    const current = ++request.current;
    setBusy(kind);
    setError(null);
    try {
      const page = await loader.current(from);
      if (current !== request.current) return;
      setItems(previous => {
        const kept = kind === "more" ? previous ?? [] : [];
        const seen = new Set(kept.map(item => item.id));
        return [...kept, ...page.items.filter(item => !seen.has(item.id))];
      });
      setCursor(page.nextCursor);
      setWarning(page.warning);
      if (kind !== "more") setGeneration(count => count + 1);
    } catch (reason) {
      if (current !== request.current) return;
      failed.current = { kind, from };
      setError(errorText(reason));
    } finally {
      if (current === request.current) {
        pending.current = false;
        setBusy(null);
      }
    }
  }, []);

  useEffect(() => {
    void run("first", null);
    return () => {
      request.current += 1;
      pending.current = false;
    };
  }, [run]);

  return {
    items,
    warning,
    error,
    busy,
    generation,
    hasMore: cursor !== null,
    pageFailed: failed.current.kind === "more",
    refresh: () => void run(items ? "refresh" : "first", null),
    /** Swaps in fresher copies of items already listed, keeping order and paging. */
    patch: (fresh: T[]) => {
      const latest = new Map(fresh.map(item => [item.id, item]));
      setItems(previous => previous && previous.map(item => latest.get(item.id) ?? item));
    },
    more: () => void run("more", cursor),
    retry: () => void run(failed.current.kind, failed.current.from),
  };
}

export function FeedError({ message, onRetry }: { message: string; onRetry: () => void }) {
  return (
    <div className="community-error" role="alert">
      <Icon name="warning" />
      <span className="selectable-text">{message}</span>
      <button className="account-button" type="button" onClick={onRetry}>Try again</button>
    </div>
  );
}

/** Loading, empty, error, retry and paging states shared by every community list. */
export function Feed<T extends { id: string }>({ feed, loadingLabel, emptyIcon, emptyTitle, emptyMessage, moreLabel, children }: {
  feed: ReturnType<typeof useFeed<T>>;
  loadingLabel: string;
  emptyIcon: string;
  emptyTitle: string;
  emptyMessage: string;
  moreLabel: string;
  children: (items: T[]) => ReactNode;
}) {
  if (!feed.items) {
    if (feed.error) return <FeedError message={feed.error} onRetry={feed.retry} />;
    return <LoadingSkeleton layout="group-feed" label={loadingLabel} />;
  }
  return (
    <>
      {feed.error && !feed.pageFailed && <FeedError message={feed.error} onRetry={feed.retry} />}
      {feed.warning && <p className="community-warning" role="status">{feed.warning}</p>}
      {feed.items.length ? children(feed.items) : !feed.error && (
        <div className="groups-empty-inline">
          <Icon name={emptyIcon} />
          <div className="groups-empty-title">{emptyTitle}</div>
          <div>{emptyMessage}</div>
        </div>
      )}
      {feed.error && feed.pageFailed && <FeedError message={feed.error} onRetry={feed.retry} />}
      {feed.hasMore && !feed.error && (
        <button className="account-button community-more" type="button" disabled={feed.busy !== null} onClick={feed.more}>
          {feed.busy === "more" ? "Loading..." : moreLabel}
        </button>
      )}
    </>
  );
}

function renderNode(node: RichNode, key: number): ReactNode {
  const children = node.children.map(renderNode);
  switch (node.kind) {
    case "text": {
      let text: ReactNode = node.text;
      if (node.code) text = <code>{text}</code>;
      if (node.bold) text = <strong>{text}</strong>;
      if (node.italic) text = <em>{text}</em>;
      if (node.underline) text = <u>{text}</u>;
      if (node.strike) text = <s>{text}</s>;
      return <span key={key}>{text}</span>;
    }
    case "paragraph": return <p key={key}>{children}</p>;
    case "heading": return <h4 key={key}>{children}</h4>;
    case "quote": return <blockquote key={key}>{children}</blockquote>;
    case "codeBlock": return <pre key={key}>{children}</pre>;
    case "bulletList": return <ul key={key}>{children}</ul>;
    case "orderedList": return <ol key={key}>{children}</ol>;
    case "listItem": return <li key={key}>{children}</li>;
    case "divider": return <hr key={key} />;
    case "link":
      // shown as text: community content must not be able to send the app anywhere
      return (
        <span key={key} className="community-link" data-tip={node.url ?? undefined}>
          {node.text || (children.length ? children : node.url)}
        </span>
      );
    default: return <span key={key}>{children}</span>;
  }
}

export function RichText({ content }: { content: RichContent }) {
  if (content.blocks.length) {
    return <div className="community-text selectable-text">{content.blocks.map(renderNode)}</div>;
  }
  if (!content.text) return null;
  return <div className="community-text community-text-plain selectable-text">{content.text}</div>;
}

function formatWhen(value: string | null) {
  if (!value) return "";
  const date = new Date(value);
  return Number.isNaN(date.valueOf())
    ? ""
    : date.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}

function Avatar({ author }: { author: ContentAuthor }) {
  const [failed, setFailed] = useState(false);
  return (
    <span className="community-avatar" aria-hidden="true">
      {author.avatarUrl && !failed
        ? <img src={author.avatarUrl} alt="" onError={() => setFailed(true)} />
        : author.name.slice(0, 1).toUpperCase()}
    </span>
  );
}

export function AuthorLine({ author, created }: { author: ContentAuthor; created: string | null }) {
  return (
    <span className="community-author">
      <Avatar author={author} />
      <span>
        <span className="community-author-name">
          <strong>{author.name}</strong>
          {author.verified && <img className="community-verified" src="/icons/verification.svg" alt="Verified" />}
          {author.role && <span className="community-role">{author.role}</span>}
        </span>
        <span className="community-date">{formatWhen(created)}</span>
      </span>
    </span>
  );
}

function ContentImage({ url, refreshKey }: { url: string | null; refreshKey: number }) {
  const [failed, setFailed] = useState(false);
  // a refresh that returns the same url still gets another attempt
  useEffect(() => setFailed(false), [url, refreshKey]);
  if (!url || failed) {
    return (
      <div className="community-image is-missing">
        <Icon name="warning" />
        <span>Image unavailable. Refresh to try again.</span>
      </div>
    );
  }
  return (
    <div className="community-image">
      <img src={url} alt="Attached to this post" loading="lazy" onError={() => setFailed(true)} />
    </div>
  );
}

export function ContentImages({ urls, count, refreshKey = 0 }: { urls: string[]; count: number; refreshKey?: number }) {
  if (!count) return null;
  return (
    <div className="community-images">
      {urls.map((url, index) => <ContentImage key={index} url={url} refreshKey={refreshKey} />)}
      {urls.length < count && <ContentImage url={null} refreshKey={refreshKey} />}
    </div>
  );
}

const compact = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 });

function ReactionArt({ reaction }: { reaction: ContentReaction }) {
  const [failed, setFailed] = useState(false);
  return reaction.imageUrl && !failed
    ? <img src={reaction.imageUrl} alt="" onError={() => setFailed(true)} />
    : <span className="community-reaction-name">{reaction.name}</span>;
}

export function Reactions({ reactions }: { reactions: ContentReaction[] }) {
  if (!reactions.length) return null;
  return (
    <span className="community-reactions" role="list" aria-label="Reactions">
      {reactions.map(reaction => {
        const total = reaction.countVisible ? ` ${reaction.count.toLocaleString()}` : "";
        const label = `${reaction.name}${total}${reaction.mine ? ", including this account" : ""}`;
        return (
          <span role="listitem" key={reaction.emoteId} className={`community-reaction ${reaction.mine ? "is-mine" : ""}`} data-tip={label}>
            <span className="sr-only">{label}</span>
            <span aria-hidden="true" className="community-reaction-body">
              <ReactionArt reaction={reaction} />
              {reaction.countVisible && <b>{compact.format(reaction.count)}</b>}
            </span>
          </span>
        );
      })}
    </span>
  );
}
