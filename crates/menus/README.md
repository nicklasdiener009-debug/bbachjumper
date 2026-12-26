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
- Smooth, dark and calm: no panels or boxes, fine lines that count something, red chalk for what is chosen or done, one pale button for the work. A colour never says something alone: a word, a number or an icon says the same.
- No sentence in the code: it goes in `text/`.
- `text/` and `art/icons.png` are copies of those in `client/ui`, until the Godot client goes.
- Fonts: Alegreya Sans, SIL Open Font License, cut down to the letters we use by `art/make_fonts.py`.
- The names of the measured line are IM Fell Double Pica with the figures of Alegreya, both SIL Open Font License, put together and renamed by `art/make_fell.py`. Its chalk is painted by `art/make_chalk.py`, the bench by `art/make_bench.py`, the clock at dawn behind the start screen by `art/make_dawn.py`.
