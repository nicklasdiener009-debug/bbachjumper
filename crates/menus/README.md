# Menus

All screens and the quiet display during play, for any engine. They lay themselves out, listen to the mouse and the keys, and come out as triangles with textures. Whoever shows the game paints those; for Unreal that is `unreal/Source/FFMenus`. So everything here is tested and looked at without an engine.

| Part | Holds |
| --- | --- |
| `src/screens/` | one file for each screen |
| `src/kit.rs` | buttons, slots, cards, bars, windows: a screen is made of these |
| `src/look.rs` | colours, icons, pictures of the models, and how the painted pieces stretch |
| `src/measured.rs` | the measured line, the look of all screens: colours, lines, red chalk, soft shades, letters, the pale button, the painted bench |
| `src/fine.rs` | signs, soft light and the scales that fill |
| `src/words.rs`, `text/` | every word a player reads, and how numbers are written |
| `src/c.rs`, `include/ff_menus.h` | the C interface |
| `art/` | the painted pieces and the scripts that make them |

Questions and wishes go through `Door`, in the words of [crates/screens](../screens/README.md). This crate does no sums about the game.

## Look at a screen

    cargo run -p ff-menus --example shot -- 1280x720 out.png build_menu 0

`machine 106`, `chest 126`, `bag 0`, `stage 0`, `health 0`, `notebook 0`, `planner 0`, `settings 0` and `hud 0` are the others, and with `game=crates/screens/sample/raid.json` also `raid 0`, `raid_report 0` and `wall_store 301`; the top of `examples/shot.rs` lists the options, such as `click=Words`. The answers come from the made-up game of `crates/screens`.

## Rules

- 1280 x 720 points at every size of the window; a larger window shows the same, sharper.
- One rule for the look: **what is missing is a thin line of warm light, what is there is real.** Large pictures of the goods right on the running game, which darkens softly behind them; no frames, boxes, tiles, textures or rulers; few words. The chosen one has light under it. A colour never says something alone.
- `Kit::beside` is the usual screen: the things at the left, the chosen one large at the right. `Kit::over` and `Kit::window` are for pages with more to read. Everything else that is shared stands in `measured.rs`.
- What is made comes together from its own pieces (`pieces.rs`): `art/parts/<item>.webp` holds which piece each point of the large picture belongs to, and the lines, cut from the model by `assets/source/models/fine/menu_parts.py`.
- No sentence in the code: it goes in `text/`.
- Tools are laid together from the pictures of their parts (`tool_look.rs`): `art/tools/`, made by `assets/source/models/fine/tool_pictures.py`; `layers.json` says where each lies in the square of its shape.
- `text/` and `art/icons.png` are copies of those in `client/ui`, until the Godot client goes.
- Font: Barlow Condensed, SIL Open Font License, cut down to the letters we use by `art/make_fonts.py`.
