# RM interface guide

This document describes the active Tauri + React interface and sets the shared
visual conventions for future changes. It is based on the current v2 source.
The current interface is dark mode only. This guide distinguishes implemented
behavior from requirements for new changes; existing exceptions are not a
license to introduce new ones. AGENTS.md remains the repository policy.

## Source files

- `ram_ui/frontend/` contains the React pages and shared components.
- `ram_ui/frontend/styles.css` imports Tailwind CSS 4, imports the shared
  token file, defines the Tailwind theme mapping, and contains the app's page
  and component styles.
- `ram_ui/frontend/tokens.css` defines the shared color, type, spacing, radius,
  motion, and layout values. The active frontend imports it from `styles.css`.
- `ram_ui/.stylelintrc.json` and the package scripts define automated
  frontend linting.
- `ram_ui/frontend/components/Walkthrough.css` styles the guided first-run tour.
- `ram_ui/src-tauri/tauri.conf.json` defines the native window dimensions.

Most of the interface uses named CSS classes. Tailwind utilities are used in
the app shell and for a small number of mapped theme values. Do not assume
that every token has a matching Tailwind utility.

## Window and navigation

The main Tauri window opens at 1200 x 760 and cannot be resized below that
size. It currently has a 36px title bar, a 56px icon navigation rail, and a flexible
main content area. The settings page and some workspaces have their own
internal sidebars. Their widths belong to those pages, not the app shell.

The title bar shows running/pending counts, the version, and custom window
controls. The navigation rail uses 44px buttons,
local icons, tooltips, and a blue active indicator. Accounts, Instances,
Groups, Private Servers, and Presets are the regular workspaces. Inventories
and Asset Manager default to hidden. Settings offers saved visibility toggles
for individual workspaces; Settings remains accessible and sits
below the rail spacer.

`--titlebar-height` still declares 40px but does not size the current title
bar. AGENTS.md also describes 40px. The implemented 36px value is recorded
here rather than changing the UI or silently treating the stale token as
the rendered height. Check the stylesheet and walkthrough inset together
before any future shell sizing change.

## Workspace layout

Keep the compact desktop layout and each page's existing composition:

- Accounts combines a compact header, account selection and actions, and
  account details and recovery flows.
  Export uses the shared modal, account picker, checkbox fields and radio-row patterns. Recommended encryption choices appear first; unprotected metadata export appears last with warning text. Password visibility is an explicit toggle, and cookie selection disables unprotected export.
- Instances shows selectable client rows with attribution and process actions
  beside a client controls panel. The panel stacks below the list on narrower layouts;
  controls are saved shared launch defaults with an explicit notice that running clients are unchanged.
- Friends uses a compact table and profile sidebar, with a single Refresh header action, inline account picker/summary, status filters, anchored menus and the standard join/confirmation dialogs. The 8px divider reuses the history resize pattern, with pointer dragging and Left/Right/Home/End keyboard controls. Details resize between 240px and 520px while preserving list space and stack below it on narrow workspaces. Job IDs use `--font-mono`, truncate visually and retain full tooltip/copy values. Playing, Studio, online, offline and unavailable states remain distinct.
- Friends table columns can be resized by pointer or keyboard, and shown or hidden from the right-click/context-menu column chooser. The Actions column fills remaining list width; other visible columns retain their configured widths. Keep the Friend column visible and preserve horizontal scrolling when fixed columns exceed available width.
- Each private server row ends with a full-width player strip under a divider: a
  muted status line (count, **No players online**, or why players are
  unavailable), then wrapping head chips. Named players open a confirm-modal
  sized popup with portrait, copyable username and ID and a profile button;
  unnamed players are muted and not clickable.
- Groups has a 300px sidebar with search and selected-account cards. An open group stacks a header row (back, icon, name, one
  Refresh for whatever is on screen), a bar with the shared tab buttons (About,
  Announcements, Forums; Left/Right arrows) and, on Announcements and Forums only,
  a single `AccountPicker` on the right (About hides it). The bar wraps so the
  picker drops to its own row when the history dock leaves too little width,
  then the scrolling content. All three rows reserve the same gutters so
  their edges align. Community posts show avatar, author, role and date above
  the content, with reaction pills below. Forums pair a 180px category list with
  the post list or open post.
- Private Servers and Presets lead with saved lists, filters, and editing flows.
  Header actions open compact add forms; preset creation uses two columns.
  Private-server rows place the ownership shield first, using ownership tokens
  for owned, unknown/checking, and not-owned results. The next icon independently
  reports invitation availability, with access and notification tokens.
- Inventories and Asset Manager use the same 270px account list as Accounts.
- Inventories uses that account sidebar, a grid/list workspace, and a
  resizable, collapsible filter panel on the right.
- Asset Manager uses creation/upload controls and tabular results.
- Settings follows a grouped-sidebar layout: a 232px `--bg-canvas` sidebar (every page sidebar uses `--bg-canvas` with a border) with
  labelled groups, icon rows, the open section's subsections nested beneath it,
  and the app version at the foot. Each section is its own page (720px column,
  title with a divider, subsections separated by dividers). Hidden pages stay
  mounted. System status is the last page; there is no right-hand panel. Saving
  happens through the unsaved-changes bar or Ctrl+S.

Discord integration controls are bordered row lists: webhooks with a pause tick
box, test button and `ActionMenu`, then events with an `ActionMenu` of
destinations. Removing a webhook confirms first. They reuse toggles and info cards. Global and per-destination switches pause
delivery while retaining saved routes. Routine explanations belong in info
cards; immediate warnings, errors, and pending feedback remain visible.

Use `min-width: 0` and `min-height: 0` where flexible panes need to shrink.
Session history is a shared, collapsible right panel across all workspaces.
It is a page sidebar (`--bg-canvas`) with a `.header-row` heading, labelled
filter rows, scrolling activity cards (avatar, name, time, event label,
copyable IDs) and a footer holding export and clear. Routine retention notes
sit in an info card.
Its 280–480px width reduces workspace space; its 8px separator supports dragging
and arrow/Home/End keyboard resizing. Activity rows use a narrow left marker
with notification colors and an explicit event label, like notifications.
The panel slides in over 240ms and out over 160ms; its dock width transitions
with it so page space tracks the panel. Drag resizing and reduced motion skip
transitions, and the closed panel is inert. The rail's Advanced Options menu,
above Settings, holds history, join-user, and update actions with local icons. Multi-account
pickers can opt into an All accounts row with `showAllAccounts`.
Preserve pane scrolling and overlay placement instead of making the whole
desktop shell scroll. Page headers commonly use `.header-row` (42px) and
`.header-title` (14px bold); larger headings use the type tokens appropriate
to their existing page. Do not force all pages into a new card or header pattern.

The frontend stylesheet includes media rules for narrower content, but a
window below the configured minimum is not a supported main-window size.
Window dimensions are CSS logical pixels; Windows and WebView2 apply display
scaling.

## Shared visual tokens

Use `var(--token-name)` for shared visual values. The current token values
are listed in `ram_ui/frontend/tokens.css`; update that file when a shared value
changes.

| Purpose | Tokens |
| --- | --- |
| Surfaces | `--bg-canvas`, `--bg-surface`, `--bg-raised` |
| Text | `--text-primary`, `--text-muted`, `--text-disabled` |
| Borders and actions | `--border-default`, `--action-primary`, `--action-danger`, `--action-muted` |
| Account identity | `--account-primary` |
| Live status | `--status-online`, `--status-studio`, `--status-warning`, `--status-danger`, `--status-neutral` |
| Roblox friend presence | `--presence-playing`, `--presence-studio`, `--presence-online`, `--presence-offline` |
| Other semantic states | `--notification-*`, `--access-*` (Settings warnings and results only, not facts about a group), `--ownership-*` |
| Guided tour | `--walkthrough-outline`, `--walkthrough-dim`, `--walkthrough-dock` |
| Typography | `--font-sans`, `--font-mono`, `--text-xs`, `--text-sm`, `--text-base`, `--text-lg`, `--text-xl` |
| Spacing | `--space-1`, `--space-2`, `--space-3`, `--space-4`, `--space-6`, `--space-8`, `--space-12` |
| Shape and motion | `--radius`, `--border-width`, `--duration-*`, `--ease-standard` |

Use Roboto for interface text. The icon component loads the project's local
icon set; use it for interface actions instead of emoji or one-off icon
libraries. Keep live account and process status distinct from static access
permissions, notification severity, and private-server ownership.

Account tags use user-selected RGB colors, separate from live-status tokens.
Each tag control is a bordered `.tag-chip` holding the compact signpost. A single
tag tints its chip with the tag color; the profile chip also names it, shows a count
for several tags, and reads "Add tag" when there are none. All names remain available
through the accessible label and tooltip. Clicking a chip opens the existing
checkbox-menu pattern. The tag editor reuses the group color picker and palette;
untagged row controls appear on hover or keyboard focus.

Identity text is its own control (`IdentityAction`): the profile name opens the
profile, and the username and user ID copy themselves. The action icon sits on the
same line and appears on hover or keyboard focus.

Per-account Roblox visibility settings use two side-by-side shared `Select`
controls with their labels above. Each audience has a static dot (`dot` option,
`--visibility-*` tokens), from green for everyone to red for no one. The profile
header keeps the status pill and tag chip together under the identity text.

Account detail sections reuse the existing cards with a six-dot drag handle.
Drag or Alt + Up/Down rearranges the actual DOM order, preserving keyboard
reading order. A local saved layout applies across accounts; identity and
recovery notices remain above the movable sections.

### Color, shape, and typography

Use the three neutral surface levels for depth, with no box shadows. Blue
`--action-primary` identifies actions, selection, and keyboard focus.
Reserve live-status colors for account, instance, and process state; use
notification, access, and ownership tokens for their separate meanings.
Destructive action buttons use `--action-danger` (`.account-button.danger`, or
`.danger-solid` for a dialog's confirm button), with a subdued disabled state. Every
destructive control highlights with `--action-danger-hover`.
Do not rely on color alone: retain text, icons, or accessible labels.

The current stylesheet has legacy exceptions: close-window hover and some
destructive controls use `--status-danger`, warning UI uses `--status-warning`, and
`--notification-warning` aliases that token. These existing uses do not
change the semantic rule for new controls.

The shared radius is 6px and the border weight is 1px. Circular status dots,
round indicators, and partial-radius edge markers are existing geometric
exceptions, not alternate card/input radius styles. Focus outlines are
typically 2px with a 2px offset and are distinct from surface borders.

Roboto is bundled locally at weights 400, 500, and 700. The type scale is
11, 13, 14, 16, and 20px. Use the shared 4px spacing scale for padding,
margins, and gaps. Fixed shell regions, icon dimensions, pane widths, and
focus offsets are structural dimensions, not additional spacing tokens.
Existing compact layouts also use calculated token values; reuse the
relevant pattern instead of inventing a new scale.

### Text roles

Every piece of text has one of these roles. Do not leave a bare element to pick up
the default white body style.

| Role | Treatment |
| --- | --- |
| Page title | `.header-title`, `--text-primary` |
| Section or card heading | Heading element, `--text-lg` or the page's existing size, `--text-primary` |
| Control label and value | `--text-primary`, `--text-sm` |
| Explanation, hint, path to another feature, footnote | `--text-muted`, `--text-sm` (`--text-xs` in dense panes) |
| Warning, error, success message | The page's warning, error or success class |

In Settings, a paragraph or a plain-text setting row is muted by default; message
classes override it. Elsewhere use the page's muted class. Write menu paths as
**Advanced Options > Session history**. Routine explanations still belong in info
cards.

### Account state marks

Account state is drawn on the avatar, not written as extra labels:

- **Presence:** the dot at the avatar's lower right.
- **Disabled:** a `ban` symbol replaces that dot (`StatusMark`) and takes the same
  presence color the dot would, in lists, the profile
  header and its status pill. Account pickers show the same symbol at the end of the
  disabled option. The row's avatar and name are dimmed.
- **Primary:** a 2px ring around the avatar (`is-primary-avatar`). It takes the tag
  color under the same single-tag rule as `tagWash`, and is `--account-primary`
  orange otherwise.

Each mark keeps an accessible name and a tooltip. Do not add "Primary" or "Disabled"
text, pills or stars next to account names. A new account state needs a decision
here before it gets a label or a mark.

Account avatars are circular everywhere. A workspace's account sidebar uses
`PresenceAvatar`, the group marker and count, and a muted selected fill with a blue
left bar, as Accounts does.

An avatar's ring is an outline, so a box that clips long names needs padding around
the avatar. `.presence-dot` is positioned against an avatar; a dot placed without one
must be set to `position: static`.

### Active comparisons and filters

When a view option changes which data is listed, such as Friends' mutual friends,
show one bordered `--bg-surface` strip between the toolbar and the list: what is
compared (small avatars), the result count in `--text-primary`, the rest muted, and
a close button that clears it. The choice itself stays in the view menu.

A selected filter in a side panel uses `--action-muted` with a primary border, not a
solid primary fill, which is kept for the main action.

`.account-button` stretches (`flex: 1`) to share a toolbar row. In a column or an
error banner, set `flex: none`.

### Icons

Use the project's PNG/SVG assets and `components/Icon.tsx`. Icons normally
load from `/icons/<name>.svg`; the component also supplies current-color SVG
variants for supported semantic actions and notifications. The shell has
its own local image helper. Keep decorative icons hidden from assistive
technology and name their containing controls. Do not add emoji or another
icon library.

## Existing shared components

Friends uses dedicated `--presence-*` tokens for Roblox's dark-theme presence scheme: playing green (`#39c582`), Studio orange (`#f57630`), online blue (`#70a0ff`), and offline gray (`#bcbec8`). Unavailable presence stays muted and has its own text label. These values come from Roblox's FoundationCss and ReactStyleGuide styles; generic process/status tokens retain their existing meanings. Activity tiles use game thumbnails or the local Roblox/Studio application logos.

Prefer these over new markup. Reuse a component when it already covers the needed behavior:

- `CopyButton` for every control that copies, `IdentityAction` (with `onCopy`) for
  identity text that copies itself, and an `ActionMenu` entry with `onCopy` for
  copying from a menu. All confirm with an animated tick alone; only a page's
  main copy button adds "Copied!" (`confirm` on `CopyButton`). Right-aligned
  value rows use `iconFirst` so values stay flush with the edge.
  `useCopyFeedback` and `CopyGlyph` in `Feedback` cover anything else.
- `RefreshIcon` for every refresh or re-check control, with `spinning` tied to
  that operation only.
- `Collapse` for content that opens and shuts under a header or sidebar row.
- `IdentityAction` for names and identifiers that open or copy themselves.
- `TagPicker` and `TagSigns` for choosing and showing tags. A single-account
  profile card with exactly one tag carries a faint wash of its colour across the
  right side (`tagWash`), eased and dithered so it never bands; account rows and account menu options use the same
  wash, at 40% strength until selected, so a tagged row never looks like the selected one. It is the only gradient used for decoration. Account menus show tags
  read-only.
- `Icon`, `AccountAvatar`, and `AccountPicker` for common account and icon UI.
- `Select` for the custom keyboard-operable selection menu.
- `SortMenu` for a list toolbar's single Sort button (sort field and order).
- `ActionMenu` and `ContextMenu` for every button and right-click action menu. They
  grow from the trigger (or the pointer) over 160ms and fold back into it over
  100ms, by setting `transform-origin` to that point; reduced motion removes both. Pass
  actions as data. Destructive actions set `danger`, come last, and sit flush against
  the others; the component drops any separator in front of them.
  `checkbox` draws a tick box (`checked` may be `"mixed"`), `leading` holds a
  sign before the label, and tag menus are built this way. Menus opened from a
  dialog stay above it for Escape.
  An entry with `children` opens a submenu beside it (hover, click or Right arrow;
  Left arrow or Escape returns). Single-choice entries set `radio` and `checked`,
  and `detail` shows the current value on the parent entry. New icons come from
  Lucide, saved to `assets/icons` and `ram_ui/frontend/public/icons`.
- `Popup`, `PopupMenu`, `DialogHeader`, `DialogActions`, and `PromptModal` for dialogs,
  custom menus, and text prompts.
- `TooltipProvider` for shared tooltips.
- `LoadingSkeleton` for pending page and data states.
- `Toast` for operation feedback.
- `ConfirmModal` for confirmation flows, alongside `PromptModal` for text input. Set
  `destructive` whenever confirming removes or closes something.
- `ReleaseNotes`, `Walkthrough`, and `WalkthroughAccounts` for startup guidance.

Every dialog uses `DialogHeader` and `DialogActions`, including form dialogs.
Larger account surfaces live in their own components (`AccountRow`,
`AccountGroupSection`, `AddAccountDialog`, `TagManagerDialog`,
`GroupEditorDialog`, `StoreRecoveryDialog`), and `ColorField` is the one color
picker for groups and tags. Add to these instead of rebuilding them in a page.

### Toolbars and button groups

Every page header is a 42px `header-row`: the title on the left and a
`PageActions` strip on the right. Inside the strip, related buttons share one
`ToolbarGroup`, a single bordered, divider-joined set of compact buttons. Unrelated
actions go in separate groups, which sit `--space-3` apart. A destructive action
sits alone in a `tone="danger"` group, and a header has at most one `primary` button.
A lone action still uses a group, so every header button looks the same. Do not
place standalone bordered buttons next to a title.

Below the header, a page toolbar reads left to right: search, then one view menu
(filter, sort and view options belong inside that menu, not as extra buttons),
with bulk or selection actions in their own row once something is selected.
Page-specific button rows should use these two components instead of new
classes. Not every page has been moved over yet: Assets, Groups, Inventories,
Settings and the Accounts sidebar still use their own rows.

Tab rows and segmented switches (tabs, lookup mode, Grid/List) share one button
style in `styles.css`; add the new row to those selectors rather than styling it again.

Dialogs come in three widths: 360px for confirmations and prompts, 520px for
forms, and 640px for dense content (export, profiles); release notes are the one
wider case. Section and card headings are `--text-lg` bold, and search boxes are
32px high with `--text-sm`.

Page headers, tables, cards, empty states, and forms are otherwise composed
from page markup and shared CSS. There is no shared `PageHeader`,
`DataTable`, `Card`, or dev-only design-system gallery. Add a shared
component when it removes real duplication or provides behavior that pages
would otherwise implement inconsistently.

## Interaction and motion

Interactive controls should expose a visible keyboard focus state, a clear
disabled state, and pending feedback for operations that take time. Preserve
the page-specific loading, empty, error, and retry behavior around data
requests. Icon-only buttons need accessible names.

### Interaction states

| State | Required behavior for applicable controls |
| --- | --- |
| Default | A readable label or accessible name and a clear action target |
| Hover | The existing surface/text treatment for the control family |
| Focus | Visible keyboard focus, including inside scrollable panes |
| Active/selected | The existing pressed or selected treatment, with semantic state where applicable |
| Disabled | Native disabled behavior where possible, subdued appearance, and no actionable hover treatment |
| Pending | Visible progress or a pending label; prevent duplicate submissions |
| Error | Visible, safe error text and a recovery/retry action when available |
| Empty | Explain the absence of data and show the relevant next action |

`Popup` supplies dialog focus containment and restores previous focus when
closed. Escape dismissal is available when an `onClose` callback is passed;
backdrop dismissal is opt-in. Give dialogs accessible titles and keep
pending/destructive flow dismissal consistent with the existing caller.
`PopupMenu` supplies initial focus, arrow/Home/End navigation, Escape dismissal
and focus restoration, and Tab dismissal. Callers provide the close callback
and own positioning and outside-pointer dismissal. Escape dismisses only the
foreground overlay; a nested menu closes before its containing dialog.

Dropdown menus must not be clipped by dialogs or scroll panes: `Select`
uses the popover top layer, and `PopupMenu` does the same when given
`anchorRef`.

The test buttons on Settings > Development are previews of each notification
kind, so they carry its colour and icon. Other buttons do not.

Account lists order themselves with `lib/accountOrder.ts`, matching the
Accounts page. `AccountPicker` labels groups and offers a saved **Show group
names** toggle.

`Select` keeps focus on its trigger and supports arrow navigation,
Enter/Space selection, Escape, and disabled options. `TooltipProvider`
provides shared `data-tip` tooltips. Tooltips supplement accessible names.

Loading skeletons use page-specific layouts with a status announcement and
`aria-busy`. Toasts distinguish info, success, warning, and error; errors
use `role="alert"`, other kinds use `role="status"`. Their minimum visible
durations are 3, 5, or 8 seconds. Clicking a notification's text copies it
and confirms with a tick. Titles are optional: use one only when it adds to a
short message. Stacks replace identical notifications and keep the newest
three. Longer messages receive reading time up to 20 seconds, with a dismiss
action and exit animation.
The countdown pauses while a notification is hovered or contains keyboard focus.
Keep persistent failures visible in the affected flow when a transient
notification would not be enough.

A single text field on an account saves when it loses focus or on Enter, and says so
beside its label with `FieldSaveState`: **Not saved**, **Saving...**, then a tick and
**Saved**. Toggles and choices there apply at once. Anything with several related
fields, such as Settings or an edit dialog, waits for a Save button.

Settings prompts to save, discard, or stay before navigation would abandon
unsaved preferences. Failed saves keep the draft available for correction.

Most shell text is not selectable. Inputs, identifiers, content, and error
messages have explicit selectable-text rules. Preserve useful copying and
the page's selection shortcuts without interfering with text editing.

### Feel

The interface should answer every action without asking for attention.

- Confirm in place. A copy shows a tick on the control for about 1.6 seconds.
  Add "Copied!" only on a page's main copy button;
  do not add a toast or notice for a successful copy. Failures still
  show visible error text. Copying a credential keeps its warning.
- Show that work is happening where it was started: the refresh icon turns, the
  label may say "Refreshing...", and the control cannot be pressed twice. A turn
  always completes, so a fast refresh still reads as one. Keep existing content
  on screen while it refreshes.
- A confirmation must not resize its control or move its neighbors.
- State changes ease over 100ms. Things that appear or open take 160 to 240ms.
- Move only what the user acted on. No looping decoration, bouncing, staggered
  entrances or motion on content that updates by itself.

### Motion

Use the shared 100/160/240ms durations and standard easing. Loading
skeletons use the 1200ms loading duration. Page changes, in the app shell and in
Settings, display their destination immediately and slide in vertically over
240ms: downwards when moving down the menu, upwards when moving up
(`useSlideDirection`). Reduced-motion CSS removes the animation; navigation has
no animation-related switching delay.

A disabled account's row dims its avatar and adds a `ban` badge; its name keeps full
contrast. Its launch card stays in place but is disabled: its contents grey out
and a `ban` icon, a short explanation and an **Enable account** button sit over it. Notices inside the
card stay readable. An expired or restricted login differs: only the profile card
stays, and the notice card fills the rest of the details panel, red for Roblox moderation
and amber for an expired login.

Sidebar sections and account groups slide open and shut with `Collapse`. They
animate height only, without fading, and closed content is inert.

The app responds to `prefers-reduced-motion: reduce`. Keep transitions tied
to the user's action, and ensure page changes and loading indicators remain
understandable when motion is reduced. Menus and dialogs should support their
existing keyboard dismissal and focus behavior.

The first-run walkthrough uses dedicated dimming, outline, and dock tokens,
highlights shell/page targets, and renders demo accounts. Its translucent,
blurred dock is an existing tour-specific treatment, not a general panel
style. Keep the tour aligned with navigation and scrolling changes.

## CSS and lint

Run `pnpm --dir ram_ui lint` after CSS or component changes. ESLint checks
the TypeScript source. Stylelint excludes `tokens.css`, where token colors
are defined, and rejects hex colors and `!important` in component and page
CSS. It applies the standard CSS rules configured in
`ram_ui/.stylelintrc.json`. The linter does not verify the full design
system, keyboard behavior, contrast, or responsive appearance; review those
in the affected interface.

Use token colors, Roboto, the shared radius, and existing focus treatments.
Avoid shadows and new one-off visual patterns. Keep CSS near the current
page styles unless multiple pages share the same visual behavior.

Frontend operations go through typed wrappers in `lib/ipc.ts`. Preserve
visible pending/error states and clean up event listeners and timers.
Never expose credentials in frontend state, notification text, or error
details merely to simplify a UI flow.

## UI review checklist

When a change affects the interface, review the affected flow at the
supported window size and check:

- Keyboard navigation, focus visibility, accessible names, and Escape behavior.
- Loading, empty, error, retry, disabled, and saving states that apply.
- Menus, popups, and tooltips near scroll boundaries and window edges.
- Readability at the minimum supported window size and the target Windows
  display scaling.
- Reduced-motion behavior, Roboto usage, token colors, and the local icon set.
- Copy and refresh controls use the shared feedback components, and disabled
  menu entries have dimmed icons as well as text.

Record manual checks in the pull request. Lint and type checking do not
replace visual or keyboard review.

This document was checked against the current source. It does not certify
that every existing page satisfies every accessibility or interaction
requirement. For new visual patterns not covered here, discuss the approach
before implementation as required by AGENTS.md.

Visited workspaces keep their mounted state when hidden. Hidden overlays and page shortcuts must not intercept input. Primary buttons keep `--text-on-action` contrast for text and icons, including pending/disabled states. Both private-server indicators use the ownership palette consistently: green for confirmed, yellow for unknown, and red for negative results.
