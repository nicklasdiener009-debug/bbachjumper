# Decisions: player and controls

**2026-12-21. The building tool lives in `crates/hands`, not in the engine.** Aiming, the grid, snapping belts to openings and joining floors turn a look into a `PlayerCommand` and a ghost. That is most of the work of a building tool, and this way it survives a change of engine and is tested without one. It may use floating point, because it only makes wishes; the simulation decides.

**2026-12-21. Grid of 50 cm, or 10 cm with a key; turns of 90 degrees.** The sides of a thing lie on the grid, not its middle. On rough land a thing stands on its highest point below, rounded up to a full step, so neighbours end up level.

**2026-12-21. Belts run along the axes with one corner between two clicked points,** leave and reach an opening straight for 1 m, and climb evenly. Either end can be clicked first.

**2026-12-21. Floors join what carries them:** the top of stairs, the top of a wall, or the nearest edge of another floor. Nobody has to count heights.

**2026-12-21. Taking away needs the key held for 0.45 s,** so nothing disappears by accident. Starting value.

**2026-12-21. `client/link` is outside the Cargo workspace,** because Godot's Rust binding takes minutes to compile and the simulation doesn't need it.

**2026-12-22. The Unreal project is text only, in `unreal/`.** C++ modules, one per area, and Python scripts that make every asset. Unreal's own binary files are results and stay out of git, so many can work at once without merging them. Areas don't know each other; the main module starts one actor for each from a list.

**2026-12-22. X north, Y east, Z up in Unreal.** Then a simulation turn is the yaw, nothing is mirrored, and the landscape splits its squares as the simulation does. Our models are turned before Unreal imports them, not in every place that uses them.

**2026-12-22. The Rust library is loaded while running, not linked.** The project compiles without it, and an old library gives a clear message.

**2026-12-22. Corners let a body slip past.** Who runs into the end of a wall no more than 20 cm deep is led past it, half as fast as they ran, unless they clearly steer the other way. A body is a box, and before this one millimetre of a door frame stopped it dead. Other way: a round body, which is slower to compute exactly in whole numbers and rolls off edges.

**2026-12-22. A ledge of 25 cm also helps in the air.** Before, a jump on stairs ended at the front of the next step. So a jump leads onto things 1.45 m high instead of 1.2 m; the lowest wall for defence is 4 m.

**2026-12-22. Areas, copies and steps back are many small wishes, not one large one.** There is no `PlaceMany` command. `crates/client-core/src/work.rs` holds the plan and sends its pieces as the ordinary wishes for building, a few at a time: a wall after the floor under it, a belt after its machines. So the server checks a pasted factory exactly as it checks a click, a broken line resumes in the middle, and what is out of reach or can't be paid yet is built when the player comes near or has the materials. The price is that a large copy grows over seconds instead of appearing at once, and that other players may build in between. A recipe may now be set from as far away as something can be built (25 m instead of 6 m), because a copied row would otherwise have to be walked along. Taking a machine away already gave its goods back from there.

- A blueprint is a copied section as text (`Section::text`). `Section::row` lays one step of the factory planner: machines side by side, a bus of splitters south of them for each thing they need and of mergers north for each thing they make. Pipes and shafts are laid by hand. Choosing and saving on screen is the menus' part.

**2026-12-23. Blueprints are kept by the player, not the world.** The copy in hand is saved on the Blueprints screen (L) into `blueprints.json` in the player's own folder, so it is there in every world, and goes to a friend as text through the clipboard. A team shelf on the server would need messages and save data of its own; that can come if sharing by text is too slow. A copy now takes the recipe, the speed and the rules of sorting gates with it, so speed and exit rules can be set from as far as a recipe (25 m, before 6 m).

**2026-12-23. A splitter in hand finds the belt.** Pointed at a level stretch of belt, a splitter, merger, sorter or post stands in it at the right height and turned so that goods run straight through; a click cuts the belt there and the goods stay on it. One step back takes it out and lays the belt whole. Raising or lowering the thing in hand turns this off.

**2026-12-23. The key for many means "all that belong together".** With a better belt in hand it replaces the whole line of the slower kind, through splitters, mergers, sorters and posts up to the machines, at most 200 pieces, and one step back takes it all back. With a sample of a machine or sorting gate in hand (the key for the same), a click on another of its kind sets it alike, and with the key for many the whole row, at most 20. Setting is not taken back by a step.

**2026-12-23. Building by hand answers at once.** The number bar is the player's own: a tap takes what is on the number, and a key held for 0.4 s puts there what was in hand before the press (machines, structures, lines and junctions; kept in the player's settings, `FactoryFighter.Bar`). The tap still acts on the press, so it never waits. A placed thing is answered by a short flash of its outline, so the ghost is away for only 0.1 s (before 0.3 s); a refused click shakes the red sketch. Held keys for turning, moving and height repeat after 0.35 s, every 0.09 s, counted by time so that every frame rate gives the same. The height of the block or line held before comes back when it is taken again (there and back, also over taking away); one step back to empty hands forgets it.

**2026-12-23. Walking has weight, and early presses count.** The client lets the wished speed build up at 45 m/s² and run out at 60 m/s² (14 in the air) before it goes to the server, so a full stop takes about a tenth of a second or less. A jump pressed up to 0.12 s before landing is done on landing. It is shaped before it is sent: the server and the client go through the same steps, and there is no new message or save data.

**2026-12-23. Dark until the land is there.** At the start and after a crossing the view stays dark until the land and what stands on it have their real shapes and pictures, at most 20 s, and then gets light in 0.8 s; menus and the bar stay visible on top. Before, white hills and checkered ground were seen for about a second. Whoever films with a camera of its own is left alone. The engine's messages in the corner are off in the game.

2026-12-26: A bot playing the whole game was caught for good in the fold of a gully on the real land: each step along one axis rose a few millimetres beside a steep drop, so the slope rule refused every way out. A body already standing on steep ground may now leave by ground that is gentle on one side. Walking is unchanged everywhere else. Animals use the same old rule in `crates/animals/src/gait.rs`, not changed here.

2026-12-26. Gathering by hand works where the player looks: any tree of a sort that a resource names (`felled`) gives its item, without using the tree up, and an ore patch or grove is dug from anywhere on it (aim within 12 m of its middle, stand within 14 m). Before, only a 3 m spot worked and trees gave nothing.

**2026-12-26. A new player starts with empty hands and works up to a factory.** Bare hands break sticks off a tree and pick loose stones off a rock, nothing more. Those two make a stone axe and a stone pick anywhere, with no bench. Harder things need a better tool: iron, copper and limestone a pick of level 1, coal, tin and lead level 2, gold, garnet and the rest level 3; trees any axe. Iron tools are made by hand near a shaping bench, steel ones near a joiner's bench, and a machine makes all of them. A better tool also works faster (stone 60%, iron 100%, steel 160%), but even steel stays far behind an extractor: the tools carry a player to the next station, the factory carries the game. So nobody is locked out, a tool never wears out and the best one in the bag is taken by itself: there is no slot to fill and no menu before the first tree. The click says what is missing ("for more you need: Stone Axe") instead of doing nothing. `tools_needed` 0 in `content/source/players.json` switches the rule off, as tests of other things do. The left button does the same as E on trees, ore and finds, since that is where a hand expects it; with a weapon drawn it strikes as before.

**2026-12-27, who is wedged against something solid may jump on steep land.** Nobody jumps on land steeper than 45 degrees, or every crag could be hopped up. But who slid down against a tree could then neither go on nor aside nor back, for good: the whole-game test found such a place on the real land. So the jump works there as long as something solid closes the way down (`wedged` in `crates/players/src/walk.rs`). Not chosen: taking such trees off the map, because players put solid things on slopes too.

**2027-01-02. Making by hand looks at the room first.** A run begins only when what it makes fits into the bag once its goods have left it; until then the goods stay in the bag and other work in the list goes first. Asking for something that has its goods but no room is refused at once (`NoRoom`). If the bag fills up during the work, the finished thing waits and comes in with the first free place. Before, the goods left the bag and the work then stood still.
