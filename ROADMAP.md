# Changes

! - modifying events requires changes in SteelMC

- PlayerInteractEvent (!)
    - sent twice, not sent in air, not sent on left click, sent once when placing, sent once when clicking interactable
    - differenciate between interact and block place
  - player
  - action
  - clicked block
  - clicked face
  - item
  - hand
  - cancelled

- BlockState
  - rework to BlockStateId/Block, look at steel internal

- World
  - get_block_entity

- Container
    - two types of containers, plugin owned and server owned
  - get/set item

- Menu
  - any container as backend
  - remove set/get-slot and replace with container handle, removing raw id.

- BlockEntity
  - container_ref()

- Inventory
  - Access container of block, display to player

- Player
  - replace set/get-inventory/enderchest with containers

- MenuBuilder
  - should player be independent of menu and have player.open_menu?

- ItemStack
  - expose components and custom data

- WIT
  - add mutable/read-only doc comments to events

# SteelMC
- Pick Item From Entity
