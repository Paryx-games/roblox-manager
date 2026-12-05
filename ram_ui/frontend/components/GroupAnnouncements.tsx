import { loadGroupAnnouncements, type Announcement } from "../lib/ipc";
import { AuthorLine, ContentImages, Feed, Reactions, RefreshButton, RichText, useFeed } from "./GroupContent";

export function GroupAnnouncements({ groupId, userId }: { groupId: number; userId: number }) {
  const feed = useFeed<Announcement>(cursor => loadGroupAnnouncements(groupId, userId, cursor));
  return (
    <section className="community-section" aria-label="Announcements">
      <div className="community-toolbar">
        <h2>Announcements</h2>
        <RefreshButton busy={feed.busy === "first" || feed.busy === "refresh"} onClick={feed.refresh} />
      </div>
      <Feed
        feed={feed}
        loadingLabel="Loading announcements"
        emptyIcon="megaphone"
        emptyTitle="No announcements"
        emptyMessage="This community has not posted an announcement."
        moreLabel="Load older announcements"
      >
        {items => items.map(item => (
          <article className="groups-card community-post" key={item.id}>
            <AuthorLine author={item.author} created={item.created} />
            <h3 className="selectable-text">{item.title}</h3>
            <RichText content={item.content} />
            <ContentImages urls={item.imageUrl ? [item.imageUrl] : []} count={item.hasImage ? 1 : 0} />
            <Reactions reactions={item.reactions} />
          </article>
        ))}
      </Feed>
    </section>
  );
}
