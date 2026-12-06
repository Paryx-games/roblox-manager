import { useCallback, useEffect, useRef, useState } from "react";
import {
  loadGroupForumCategories,
  loadGroupForumComments,
  loadGroupForumPosts,
  type ForumCategory,
  type ForumComment,
  type ForumPost,
} from "../lib/ipc";
import { AuthorLine, ContentImages, errorText, Feed, FeedError, Reactions, RichText, useFeed, useRefreshTarget } from "./GroupContent";
import { Icon } from "./Icon";
import { LoadingSkeleton } from "./LoadingSkeleton";

type Source = { groupId: number; userId: number; categoryId: string };

function replyLabel(count: number | null) {
  if (count === null) return "Replies";
  return count === 1 ? "1 reply" : `${count.toLocaleString()} replies`;
}

function PostMarks({ post }: { post: ForumPost }) {
  return (
    <>
      {post.pinned && <span className="community-mark"><Icon name="pin" /> Pinned</span>}
      {post.locked && <span className="community-mark"><Icon name="lock" /> Locked</span>}
    </>
  );
}

function CommentBody({ comment, refreshKey }: { comment: ForumComment; refreshKey: number }) {
  return (
    <>
      <AuthorLine author={comment.author} created={comment.created} />
      <RichText content={comment.content} />
      <ContentImages urls={comment.imageUrls} count={comment.imageCount} refreshKey={refreshKey} />
      <Reactions reactions={comment.reactions} />
    </>
  );
}

function Replies({ replies, refreshKey }: { replies: ForumComment[]; refreshKey: number }) {
  return <>{replies.map(reply => <div className="community-reply" key={reply.id}><CommentBody comment={reply} refreshKey={refreshKey} /></div>)}</>;
}

function MoreReplies({ source, threadId, shown, cursor, refreshKey }: { source: Source; threadId: string; shown: ForumComment[]; cursor: string | null; refreshKey: number }) {
  const [replies, setReplies] = useState<ForumComment[]>([]);
  const [next, setNext] = useState(cursor);
  const [done, setDone] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const pending = useRef(false);
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => { mounted.current = false; };
  }, []);

  async function load() {
    if (pending.current) return;
    pending.current = true;
    setBusy(true);
    setError(null);
    try {
      const page = await loadGroupForumComments(source.groupId, source.userId, source.categoryId, threadId, null, next);
      if (!mounted.current) return;
      setReplies(previous => {
        const seen = new Set([...shown, ...previous].map(reply => reply.id));
        return [...previous, ...page.items.filter(reply => !seen.has(reply.id))];
      });
      setNext(page.nextCursor);
      setDone(page.nextCursor === null);
    } catch (reason) {
      if (mounted.current) setError(errorText(reason));
    } finally {
      pending.current = false;
      if (mounted.current) setBusy(false);
    }
  }

  return (
    <>
      <Replies replies={replies} refreshKey={refreshKey} />
      {error ? <FeedError message={error} onRetry={() => void load()} /> : !done && (
        <button className="account-button community-more" type="button" disabled={busy} onClick={() => void load()}>
          {busy ? "Loading..." : "Show more replies"}
        </button>
      )}
    </>
  );
}

function PostThread({ source, post, reloads }: { source: Source; post: ForumPost; reloads: number }) {
  const feed = useFeed<ForumComment>(cursor =>
    loadGroupForumComments(source.groupId, source.userId, source.categoryId, post.id, post.firstCommentId, cursor));
  useRefreshTarget(feed.refresh, feed.busy !== null);
  return (
    <>
      <article className="groups-card community-post">
        <AuthorLine author={post.author} created={post.created} />
        <h3 className="selectable-text">{post.title}</h3>
        <div className="community-marks"><PostMarks post={post} /></div>
        <RichText content={post.content} />
        <ContentImages urls={post.imageUrls} count={post.imageCount} refreshKey={reloads} />
        <Reactions reactions={post.reactions} />
      </article>
      <div className="community-toolbar">
        <h2>{replyLabel(post.replyCount)}</h2>
      </div>
      <Feed
        feed={feed}
        loadingLabel="Loading replies"
        emptyIcon="message-square"
        emptyTitle="No replies"
        emptyMessage="Nobody has replied to this post yet."
        moreLabel="Load more replies"
      >
        {items => items.map(comment => (
          <article className="groups-card community-post" key={comment.id}>
            <CommentBody comment={comment} refreshKey={feed.generation} />
            {(comment.replies.length > 0 || comment.hasMoreReplies) && (
              <div className="community-replies">
                <Replies replies={comment.replies} refreshKey={feed.generation} />
                {comment.hasMoreReplies && comment.threadId && (
                  <MoreReplies
                    // a successful thread refresh drops replies paged in from older data
                    key={`${feed.generation}:${comment.repliesCursor ?? ""}`}
                    refreshKey={feed.generation}
                    source={source}
                    threadId={comment.threadId}
                    shown={comment.replies}
                    cursor={comment.repliesCursor}
                  />
                )}
              </div>
            )}
          </article>
        ))}
      </Feed>
    </>
  );
}

function CategoryPosts({ source }: { source: Source }) {
  const feed = useFeed<ForumPost>(cursor => loadGroupForumPosts(source.groupId, source.userId, source.categoryId, cursor));
  const [open, setOpen] = useState<ForumPost | null>(null);
  const [reloads, setReloads] = useState(0);
  const [reloading, setReloading] = useState(false);
  const [reloadError, setReloadError] = useState<string | null>(null);
  const reloadPending = useRef(false);
  const alive = useRef(true);
  useEffect(() => {
    alive.current = true;
    return () => { alive.current = false; };
  }, []);

  // Roblox has no single-post lookup here, so an open post is refreshed from the
  // first page and matched by id. The list keeps its paging and the thread stays open.
  async function reloadOpen() {
    if (!open || reloadPending.current) return;
    reloadPending.current = true;
    setReloading(true);
    setReloadError(null);
    const id = open.id;
    try {
      const page = await loadGroupForumPosts(source.groupId, source.userId, source.categoryId, null);
      if (!alive.current) return;
      feed.patch(page.items);
      const fresh = page.items.find(post => post.id === id);
      if (fresh) {
        setOpen(current => current?.id === id ? fresh : current);
        setReloads(count => count + 1);
      }
    } catch (reason) {
      if (alive.current) setReloadError(errorText(reason));
    } finally {
      reloadPending.current = false;
      if (alive.current) setReloading(false);
    }
  }

  useRefreshTarget(open ? () => void reloadOpen() : feed.refresh, open ? reloading : feed.busy !== null);

  // the list stays mounted behind an open post so paging is not lost
  return (
    <>
      {open && (
        <div className="community-section">
          <div className="community-toolbar">
            <button className="groups-back-button" type="button" autoFocus onClick={() => setOpen(null)}>
              <Icon name="chevron-down" />
              Back to posts
            </button>
          </div>
          {reloadError && <FeedError message={reloadError} onRetry={() => void reloadOpen()} />}
          <PostThread key={open.id} source={source} post={open} reloads={reloads} />
        </div>
      )}
      <div className="community-section" hidden={open !== null}>
        <div className="community-toolbar">
          <h2>Posts</h2>
        </div>
        <Feed
          feed={feed}
          loadingLabel="Loading posts"
          emptyIcon="message-square"
          emptyTitle="No posts"
          emptyMessage="Nothing has been posted in this category yet."
          moreLabel="Load more posts"
        >
          {items => (
            <ul className="community-post-list">
              {items.map(post => (
                <li key={post.id}>
                  <button className="community-post-row" type="button" onClick={() => setOpen(post)}>
                    <AuthorLine author={post.author} created={post.created} />
                    <span className="community-post-title">{post.title}</span>
                    {post.content.text && <span className="community-post-preview">{post.content.text}</span>}
                    <span className="community-post-footer">
                      <PostMarks post={post} />
                      <span><Icon name="message-square" /> {replyLabel(post.replyCount)}</span>
                      {post.imageCount > 0 && <span>{post.imageCount === 1 ? "1 image" : `${post.imageCount} images`}</span>}
                    </span>
                    <Reactions reactions={post.reactions} />
                  </button>
                </li>
              ))}
            </ul>
          )}
        </Feed>
      </div>
    </>
  );
}

export function GroupForums({ groupId, userId }: { groupId: number; userId: number }) {
  const [categories, setCategories] = useState<ForumCategory[] | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const request = useRef(0);

  const load = useCallback(async () => {
    const current = ++request.current;
    setBusy(true);
    setError(null);
    try {
      const found = await loadGroupForumCategories(groupId, userId);
      if (current !== request.current) return;
      setCategories(found);
      setSelected(previous => found.some(category => category.id === previous) ? previous : found[0]?.id ?? null);
    } catch (reason) {
      if (current === request.current) setError(errorText(reason));
    } finally {
      if (current === request.current) setBusy(false);
    }
  }, [groupId, userId]);

  useEffect(() => {
    void load();
    return () => { request.current += 1; };
  }, [load]);

  useRefreshTarget(() => void load(), busy);

  if (!categories) {
    return error
      ? <FeedError message={error} onRetry={() => void load()} />
      : <LoadingSkeleton layout="group-feed" label="Loading forums" />;
  }
  const category = categories.find(item => item.id === selected);
  return (
    <section className="community-forums" aria-label="Forums">
      <nav className="community-categories" aria-label="Forum categories">
        <div className="community-toolbar">
          <h2>Categories</h2>
        </div>
        {categories.map(item => (
          <button
            key={item.id}
            type="button"
            className={`community-category ${item.id === selected ? "is-active" : ""}`}
            aria-current={item.id === selected ? "true" : undefined}
            data-tip={item.description || undefined}
            onClick={() => setSelected(item.id)}
          >
            {item.name}
          </button>
        ))}
      </nav>
      <div className="community-section">
        {error && <FeedError message={error} onRetry={() => void load()} />}
        {category ? (
          <CategoryPosts key={category.id} source={{ groupId, userId, categoryId: category.id }} />
        ) : (
          <div className="groups-empty-inline">
            <Icon name="message-square" />
            <div className="groups-empty-title">No forums</div>
            <div>This community has no forum categories that this account can see.</div>
          </div>
        )}
      </div>
    </section>
  );
}
