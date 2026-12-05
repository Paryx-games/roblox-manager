import { AccountAvatar } from "./AccountAvatar";
import { ActionMenu } from "./ActionMenu";
import { canJoinFriend, friendLabel } from "../lib/friends";
import type { Friend } from "../lib/ipc";

export function FriendContextMenu({friend, busy, multiInstance, onCopy, onJoin, onManage, onView, onProfile}: {
  friend:Friend; busy:boolean; multiInstance:boolean; onCopy:(value:string,label:string)=>Promise<boolean>;
  onJoin:(friend:Friend, expectedJobId?:string,requireNewInstance?:boolean)=>void; onManage:(friend:Friend,action:"remove"|"block")=>void; onView:()=>void; onProfile:(id:number)=>void;
}) {
  return <ActionMenu
    label={`Options for ${friendLabel(friend)}`}
    tip="Friend options"
    disabled={busy}
    header={<div className="action-menu-identity"><AccountAvatar account={{...friend,label:friendLabel(friend)}} className="account-picker-avatar"/><span><strong>{friendLabel(friend)}</strong><small>{friend.username?`@${friend.username}`:`User ${friend.userId}`}</small></span></div>}
    items={[
      canJoinFriend(friend) && {label:"Join game",icon:"launch",onSelect:()=>onJoin(friend)},
      canJoinFriend(friend) && multiInstance && {label:"Join in new instance",icon:"windows",onSelect:()=>onJoin(friend,undefined,true)},
      canJoinFriend(friend) && Boolean(friend.jobId) && {label:"Join same server",icon:"link",onSelect:()=>onJoin(friend,friend.jobId!)},
      "separator",
      Boolean(friend.username) && {label:"Copy username",icon:"copy",onCopy:()=>onCopy(friend.username,"username")},
      {label:"Copy user ID",icon:"copy",onCopy:()=>onCopy(String(friend.userId),"user ID")},
      Boolean(friend.jobId) && {label:"Copy Job ID",icon:"copy",onCopy:()=>onCopy(friend.jobId!,"Job ID")},
      "separator",
      {label:"View profile",icon:"accounts",onSelect:onView},
      {label:"Open profile in browser",icon:"browser",onSelect:()=>onProfile(friend.userId)},
      {label:"Remove friend",icon:"remove-group",danger:true,onSelect:()=>onManage(friend,"remove")},
      {label:"Block user",icon:"lock",danger:true,onSelect:()=>onManage(friend,"block")},
    ]}
  />;
}
