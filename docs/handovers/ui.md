# Menus and screens (2026-12-28)

The new look ("built in front of you", see the decisions) is in on every page. The planner's drawing, the settings and the chat only have its lettering and light.

**Where things are**

- Screens: `crates/menus/src/screens/`. The look in one place: `measured.rs` (colours, lines, buttons, type), `kit.rs` (windows, slots, buttons of the older pages), `look.rs` (pictures and fonts, read in threads: a picture may be missing for a moment). Words: `crates/menus/text/*.json`. Data: `crates/screens/src/answers.rs`.
- During play: `hud.rs` (life, `food` and `water`, goal), `quick.rs` (the ten numbers). Bag and chest: `bag.rs`, `actions.rs`, `ground.rs`. Crafting: `craft.rs`. Building: `build.rs`.
- Pictures without the engine: `cargo run -p ff-menus --example shot`. Click tests: `crates/menus/tests/clicks.rs`; on a real server: `crates/client-lib/tests/two_players.rs`.

**What works and must stay**

- Bag, chest, crafting and the build menu open as windows over the game. All other pages still fill the screen.
- Holding the craft button makes one after the other; a number of runs can be queued too. Bench recipes are listed and say which bench.
- Tools, weapons and buildings are dragged onto the numbers; the server checks what is held (`Holds`).
- A click on a thing in the bag lists what can be done with it: make, eat, equip, split, drop.
- A drawn weapon is put away for what a menu does. Every page can be reached with a controller, and its buttons can be changed.

**Decided about the look**

- Few words, few tabs, hardly any descriptions, windows over the game, no story text.
- Turned down: gears with glowing windows (childish, overdone), fine lines with much text (too much), plain dark panels (uncreative), iron and oak frames (copied), a workbench with small pictures (cheap).

**Open**

- Not compiled or tried in Unreal: `FFMenus`, `FFHands`, `FFPlayerController`, `FFGameMode`. Above all dragging with the mouse and with a controller, and the wheel in a fight: the thrust is the middle button, so a notch can change the weapon.
- The numbers sit in the settings file without a version; older builds skip what they don't know.
- Goods without pieces for crafting fill from the foot up instead (`craft.rs`, `fills`): the staffs.
- Drawn in the game and in the menus only as plain shapes (`standin.py`): blending vat, stud fold, trencher table, the signal posts, barge, skiff and rail cart. They need models.
- What a building in hand lacks comes from the engine as "needs: plank 12 3" and is drawn as pictures (`needed` in `hud.rs`).
- A stack in a chest can't be split: chests keep counts, not slots.
- The privacy screen waits for its wording to be approved.
