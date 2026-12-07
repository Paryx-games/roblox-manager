---
description: "Keep a large account list manageable with aliases, groups, pins, sorting and tags."
icon: tags
---

# Organize and tag accounts

## Aliases, groups, pins and sorting

Use these tools to find accounts quickly:

* **Aliases** add recognizable names.
* **Groups** organize larger collections.
* **Pins** keep frequent accounts at the top of their group in **Custom** order. The other sort modes ignore them.

Search and sorting help navigate larger lists. **Sort** opens **Sort by** and **Order** submenus; the order applies to every mode except **Custom**, which you arrange by dragging. Custom ordering is separate from automatic sort modes. Account details include available profile, presence, inventory and connection information; missing API data may need a refresh.

Groups can be renamed, recolored or deleted from their right-click menu.

## Select several accounts

Use `Ctrl`-click to add or remove individual accounts, or `Shift`-click for a range. Press `Ctrl`+`A` to add every visible account to the selection. Accounts hidden by the search or tag filter are not added, but a hidden account that is already selected stays selected. Use **Clear selection** to start over. Multi-account pickers in other workspaces offer **All accounts** for eligible accounts.

With several accounts selected, the page lists each one with its status and tells you how many can launch. **Launch** and **Open to home screen** act on the accounts that can, and skip any that are disabled, have an expired login or are restricted, saying how many were left out. **Open browsers** skips only disabled accounts. The **...** menu beside **Clear selection** can pin, unpin, disable, enable or remove all selected accounts at once; removing asks you to confirm.

## Tags

Tags appear as small chips with colored signposts on account rows. Click an account's chip to check or uncheck its tags directly. The chip beside the profile name shows the tag's name, a count for several tags, or **Add tag**. Account rows show up to three signs, followed by **+N** for any additional tags. Hover over a chip to see all names. Untagged accounts reveal the tag control on hover or keyboard focus.

Choose **Manage tags** (or **Create a tag**) from a tag menu to create or edit a name and color, using the same color controls as groups. Names are unique without regard to case, limited to 40 characters, and you can keep up to 128 tags. Renaming or recoloring preserves assignments and preset references; deleting a tag removes it from every account, and presets using it must be edited before launching. Existing tags without a saved color start with a neutral color.

Account menus, and the account lists in Inventories and Asset Manager, follow the order of the Accounts list: saved group order with ungrouped accounts last, and the sort chosen under **Sort** inside each group. Menus label each group; **Show group names** at the bottom of a menu turns the labels off.

Account menus in other workspaces and dialogs show each account's tags, and tint accounts that have exactly one. Hover over an option to see the tag names. Tags cannot be edited from these menus.

The tag button beside **Sort** filters the sidebar. Its menu can match any selected tag or **Match all selected tags**. **Select matching accounts** replaces the current selection with visible matches for batch actions. **Show all accounts** clears the filter.

With several accounts selected, the profile tag menu shows shared tags and marks partially assigned tags as **Some selected**. Checking a partial tag applies it to every selected account. Unchecking a shared tag removes it from the selection while preserving other assignments. Tag edits never change account groups.

Tags are saved with the encrypted account store and retained during credential replacement. Existing stores load with no tags. Older RM versions ignore tag fields and can discard them if they save the store, so retain a backup before downgrading.
