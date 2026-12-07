import assert from "node:assert/strict";
import test from "node:test";
import {clampFriendsSidebar, fitColumnWidths, canJoinFriend, friendCounts, isFriendLaunchProgress, reconcileFriendsSelection, visibleFriends} from "../frontend/lib/friends.ts";

test("friend details resizing keeps a useful list width and clamps both limits",()=>{
  assert.equal(clampFriendsSidebar(100,1200),240);
  assert.equal(clampFriendsSidebar(900,1200),520);
  assert.equal(clampFriendsSidebar(500,800),372);
  assert.equal(clampFriendsSidebar(320,1000),320);
});
const friend=(userId,name,status,jobId=null)=>({userId,displayName:name,username:`user${userId}`,status,jobId,avatarUrl:"",activity:"",placeId:null,gameName:null,gameIcon:null});
const friends=[friend(1,"Zed","playing","12345678-1234-4234-8234-123456789abc"),friend(2,"Beta","studio"),friend(3,"Alpha","online"),friend(4,"Delta","offline"),friend(5,"Echo","unknown")];
test("friend counts classify every friend exactly once",()=>{
 const counts=friendCounts(friends);assert.deepEqual(counts,{all:5,playing:1,studio:1,online:1,offline:1,unknown:1});assert.equal(counts.playing+counts.studio+counts.online+counts.offline+counts.unknown,counts.all);
});
test("friend search is local and matches display names and usernames",()=>{
 assert.deepEqual(visibleFriends(friends,"  ALPHA ","all","status").map(friend=>friend.userId),[3]);
 assert.deepEqual(visibleFriends(friends,"user2","all","status").map(friend=>friend.userId),[2]);
 assert.equal(visibleFriends(friends,"nomatch","all","status").length,0);
});
test("status filters and every supported sort preserve the input",()=>{
 assert.deepEqual(visibleFriends(friends,"","playing","status").map(friend=>friend.userId),[1]);
 assert.deepEqual(visibleFriends(friends,"","all","status").map(friend=>friend.userId),[1,2,3,4,5]);
 assert.deepEqual(visibleFriends(friends,"","all","nameAsc").map(friend=>friend.userId),[3,2,4,5,1]);
 assert.deepEqual(visibleFriends(friends,"","all","nameDesc").map(friend=>friend.userId),[1,5,4,2,3]);
 assert.deepEqual(visibleFriends(friends,"","all","userAsc").map(friend=>friend.userId),[1,2,3,4,5]);
 assert.deepEqual(visibleFriends(friends,"","all","userDesc").map(friend=>friend.userId),[5,4,3,2,1]);
 assert.deepEqual(friends.map(friend=>friend.userId),[1,2,3,4,5]);
});
test("selection survives filtering and drops removed friends after refresh",()=>{
 const selected=new Set([1,2,99]);assert.deepEqual([...reconcileFriendsSelection(selected,friends)],[1,2]);assert.deepEqual([...selected],[1,2,99]);
 assert.deepEqual([...reconcileFriendsSelection(selected,[])],[]);
});
test("playing friends with a Place ID can be joined without a cached Job ID",()=>{
 assert(canJoinFriend({...friends[0],placeId:123}));
 assert(canJoinFriend({...friends[0],jobId:null,placeId:123}));
 assert(!canJoinFriend(friend(6,"Hidden server","playing")));
 assert(!canJoinFriend({...friends[0],placeId:null}));
 for(const friend of friends.slice(1))assert(!canJoinFriend(friend));
 assert.equal(friends[0].jobId,"12345678-1234-4234-8234-123456789abc");
});
test("friend launch progress only matches its source friend and account",()=>{
 const progress={userId:1,friendTargetId:7};
 assert(isFriendLaunchProgress(progress,1,7));
 assert(!isFriendLaunchProgress(progress,2,7));
 assert(!isFriendLaunchProgress(progress,1,8));
 assert(!isFriendLaunchProgress({...progress,friendTargetId:null},1,7));
});

test("friend columns narrow towards their minimums only when they do not fit",()=>{
  const columns=[{width:300,minWidth:100},{width:200,minWidth:100}];
  assert.deepEqual(fitColumnWidths(columns,600),[300,200]);
  assert.deepEqual(fitColumnWidths(columns,350),[200,150]);
  assert.deepEqual(fitColumnWidths(columns,50),[100,100]);
  assert.deepEqual(fitColumnWidths(columns,0),[300,200]);
});

test("playing friends with no game details sort after joinable ones",()=>{
 const joinable={...friend(1,"Zed","playing"),placeId:1818};
 const hidden={...friend(2,"Alpha","playing"),placeId:null};
 const online=friend(3,"Beta","online");
 assert.deepEqual(visibleFriends([hidden,online,joinable],"","all","status").map(item=>item.userId),[1,2,3]);
 assert.deepEqual(visibleFriends([hidden,joinable],"","playing","status").map(item=>item.userId),[1,2]);
});

test("mutual friends are the viewer's friends that the other account also has",async()=>{
 const {mutualFriends}=await import("../frontend/lib/friends.ts");
 const mine=[friend(1,"A","online"),friend(2,"B","offline"),friend(3,"C","playing")];
 assert.deepEqual(mutualFriends(mine,[{userId:3},{userId:1},{userId:99}]).map(item=>item.userId),[1,3]);
 assert.deepEqual(mutualFriends(mine,[]),[]);
});

test("the comparison account defaults to the one under the primary and skips the viewer and expired logins",async()=>{
 const {defaultCompareAccount,compareCandidates}=await import("../frontend/lib/friends.ts");
 const account=(userId,extra={})=>({userId,isPrimary:false,cookieExpired:false,...extra});
 const list=[account(1),account(2,{isPrimary:true}),account(3),account(4)];
 assert.equal(defaultCompareAccount(list,2),3);
 assert.equal(defaultCompareAccount(list,3),4);
 assert.equal(defaultCompareAccount([account(1),account(2,{isPrimary:true}),account(3,{cookieExpired:true}),account(4)],2),4);
 assert.equal(defaultCompareAccount([account(1,{isPrimary:true}),account(2)],2),1);
 assert.equal(defaultCompareAccount([account(1),account(2)],1),2);
 assert.equal(defaultCompareAccount([account(1,{isPrimary:true})],1),null);
 assert.equal(defaultCompareAccount([],null),null);
 assert.deepEqual(compareCandidates(list,2).map(item=>item.userId),[1,3,4]);
});
