# Single-player campaign compatibility

Status of every major system the campaign needs. `State` is what the code does
today (2026-12-10), not what the design plans.

Legend: **done** works and is tested; **partial** works with a stated gap;
**none** not implemented.

| System | Original behaviour | Rust state | Depends on |
|---|---|---|---|
| World geometry | BSP30 hulls, nodes, planes | **done**: parsed and traced (`hl-physics`, `hl-engine`) | — |
| Brushes and doors | solid brush entities, moving doors | **partial**: solid brushes collide; doors do not move | game entity thinking |
| Player movement | `PM_PlayerMove`, duck, ladders, water | **done**: ported, 5/9 oracle scenarios match | oracle identity for `touched` |
| Player state | health, armor, view, ground, duck | **partial**: state exists, no damage or items | damage system |
| Entity system | edicts, spawn/remove, think | **partial**: table, ids, free list, tick thinking schedule | class behaviours |
| Triggers | touch, use, multi_manager | **none** | entity thinking + touch dispatch |
| Weapons | recoil, damage, spread, prediction | **none** | entities, animation, input |
| Ammunition and items | pickups, inventory | **partial**: inventory fields only | triggers, entities |
| NPCs and AI | schedules, senses, navigation | **none** | entities, animation, damage, node graph |
| Damage and death | `TakeDamage`, gibs, respawn | **none** | entities |
| Studio models | MDL v10, sequences, hitboxes | **partial**: parsed; not rendered or animated | renderer, animation |
| Sprites and decals | SPR, decals | **partial**: SPR parsed | renderer |
| Sounds | WAV, spatial, ambient | **partial**: WAV parsed; no mixer | audio device |
| Doors, trains, lifts | push entities, path tracks | **none** | entity thinking, movement of brushes |
| Scripted sequences | `scripted_sequence`, sentences | **none** | AI, animation, audio |
| Level transitions | `trigger_changelevel`, save/load | **none** | save format, game state |
| HUD and input | client DLL, HUD sprites | **none** | renderer, input |
| Networking | protocol, prediction | **none** (out of scope until H11) | engine |

## Smallest useful vertical slice

A campaign slice needs, in this order:

1. entity thinking and touch dispatch (`func_button`, `trigger_once`);
2. moving brush entities (`func_door`, `func_plat`) so the c1a0 corridor works;
3. a renderer that draws world geometry and brush models;
4. player weapons and damage, then one NPC.

Steps 1 and 2 also unblock the two parity scenarios that still diverge
(`wall`, `bhop`), because both interact with the moving `doorbars` door at the
c1a0 spawn.

## What a parsed map does not prove

Loading `c1a0` proves the BSP, the entity lump and the collision world. It does
not prove rendering, sound, AI, triggers or a playable level.
