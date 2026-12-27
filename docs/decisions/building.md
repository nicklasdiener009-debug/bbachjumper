# Building

None of these is a decision of the person.

**2026-12-22, things may stay in the air.** When what carried something is removed, it stays where it is and can still carry more. Players know this from other factory games, and nobody loses a floor full of machines by taking away one post. Other way: things fall or go too, which needs rules about what holds what and makes every rebuilding a risk.

**2026-12-22, lines may cross each other.** Belts, lifts and shafts pass through one another, but never through a block. Crossing without a bridge keeps building quick, and nothing in the simulation depends on it. Other way: lines block each other like blocks do.

**2026-12-22, removing gives back today's price.** What is given back follows from the content of now, not from what was once paid. So a save holds no prices, and the client can show the amount beforehand. After an update that changes a price, old things give back the new one.

**2026-12-22, a structure can have several solid parts.** They are data (`boxes_cm`), used by bodies on server and client and by lines. So one climbs stairs, and people and belts go through a doorway. Other blocks keep out of the whole size, so nothing can be built into a doorway or onto a step.

**2026-12-22, a line may touch the blocks at its two ends only within 1.5 m of the port.** That leaves room to turn right behind the port, also at small junctions, but not to run back through a machine.

**2026-12-22, doors and gates open and shut.** What moves is data (`leaf_cm`). A new door is open. Only the own team can move it, from 6 m at most; whoever is not of the team walks through an open one and has to break a shut one. A door doesn't shut on a body or on a belt: the answer is `Blocked`, and nobody is ever pushed. The server alone decides, and the door moves on screen when its word arrives, so it never swings back. Other way: a door that pushes people aside, which needs rules for people between a door and a wall, and is a weapon.

**2026-12-22, walls reach into each other by half their thickness.** Walls, doors and gables stand on the edges between squares. So at a corner, and where a gable meets a roof, each needs the space of the other for half its thickness. Structures may share that much and no more; machines share nothing. Other way: walls that end before the corner, which leaves holes or needs corner pieces.

**2026-12-23, lines come along by themselves.** Where an opening of something in hand looks straight at a fitting one at most 8 m away, the belt, pipe or shaft between them is part of the ghost and of the click. It is of the kind that was laid last, or of the copy's own kind. Belts and pipes only from or to a splitter, merger or other junction, because what one machine makes is seldom what the next one needs. Shafts only within what is placed together, so that no two power networks become one unasked. The key for picking many keeps all of it away. Other way: only where the player lays them, which makes a row of ten machines thirty clicks.

**2026-12-23, copies are pulled into rows like machines.** A copy is therefore built when the button is let go. The wheel moves the pieces apart; splitters pulled along a row of machines take the machines' distance by themselves. No more than 400 pieces in one pull, as for a copy.

**2026-12-23, areas for belts and for taking away.** With a belt in hand, a pull from where no opening is lays every slower belt in the area anew; faster ones stay. While taking away, a pull from the bare ground marks an area, and only holding the button afterwards takes it away.

**2026-12-23, building is still paid from the bag, but a chest fills it with one key.** The use key at an own chest takes what the plan in hand still lacks, through the ordinary wish to take. Other way: paying straight out of chests nearby. That would change what raiders can find and what carrying means, so it is a rule for the person to decide.

**2026-12-25, what is in hand hovers as itself.** A see-through copy of the real model follows the aim, blue where it fits and red where it doesn't, with its footprint and openings as lines. Belts, pipes, shafts and lifts show as themselves too. What has no model and everything past 200 pieces stay lines. Only the first look of a model shows (`M_Ghost` in `unreal/Make/player.py`).

**2026-12-25, moving is taking away and building anew in one click.** The many key with the pick key takes up what is looked at; while copying, the pick key takes up everything marked. It stays where it is until it is set down. Belts and shafts that hang on it find a new way; one that finds none is taken down. One step back undoes the whole move. No new command: the server sees ordinary wishes, so goods inside come back into the bag as with any taking away. Other way: a command that moves a thing with its contents, which the server would have to check anew for reach, room and raids.

**2026-12-25, one belt for the whole row.** Holding the many key while a belt is about to be connected lays the same belt for every pair of the two rows that its ends stand in.

**2026-12-25, a step back is what one click did.** Also when that click changed settings or took several steps.

**2026-12-26. Machines and houses are raised by hand.** One click no longer sets up a machine. It sets out an outline, which costs nothing and stands in nobody's way; every member of the team can fit the goods it is made of (each press puts in the next sort, in any order, as much as the bag has) and with three blows of the hammer it stands. Walls, floors, stairs, roofs and doors need one blow. Holding the key goes on by itself, so a wall takes about a second. Nothing can be done wrong: it is meant to be work with the hands, not a puzzle. Belts, shafts, pipes, posts and decorations are still set at once.

- **The Raising Crane** (wood and nails, from the first charter) sets up at once, within 60 m, what the team has standing already and has the goods for. So each kind is raised by hand once, and a factory still grows by copies and blueprints. Without the goods it becomes an outline, so a plan can be laid before it can be paid.
- An outline is nothing built: it is kept like a parcel (save section 51, only while there are any), and the machine keeps its id. All rules of placing are asked when it is set out and again with the last blow. Its goods come back when it is taken away. Machines can be raised at any hour; walls and floors follow the rule for changing walls, so from signing up for a raid on they wait. A step back never waits for a hammer: what it gives back as an outline can be taken away again at once, and lines that hung on it are laid when it stands. Parts of a plan above the limit of outlines wait for their turn.
- A copied piece of factory waits at its outlines: belts and settings follow by themselves as soon as a machine stands.
- `raise_by_hand` 0 brings back building with one click.

**2026-12-26, heavy machines are heaved up, and help makes it faster.** A machine of 400 cubic metres or more (`raise_heavy_m3`, about two thirds of them) is not hammered when its goods are in: it takes 12 heaves of one player alone, under four seconds with the key held. A horse or hand cart beside it makes each heave count for 2, the counterweight of a Raising Crane near by for 3, somebody of the team beside it for 4, a crane with somebody at it or at the machine for 6. Only the best counts. So a pair needs 3 heaves between the two of them, and one alone 12. Help is what stands there at that moment: nobody has to agree to anything, nothing new is saved, and nothing needs a second player. The crane still sets up copies of what stands at once, alone as well; making that slow for a single player would have taken away what they have. Other way: beams as things to carry through the world by two, a large new system for a few seconds of play.

**2026-12-26, by parts.** The combination of parts decides the machine: 60 machines have 54 different sets of sorts in their price. So the build menu has a page that goes the other way: the player puts parts together and sees which machines they make, nearest to the bag first. It needs no command and no extra recipes. What is raised by hand can be chosen without its goods, since those are fitted later.

**2026-12-26, pieces snap to each other.** What is looked at decides where a building piece goes (`crates/hands/src/snap.rs`): floors and foundations go on level and flush, walls take the edge of a floor nearest the look and stand on or beside walls, posts take its corners, steps turn to it, roofs climb course by course. Looking at the ground just beside a floor carries it on. The fine grid switches all of this off. Foundations (4 x 1 x 4 m, timber and stone) may sink into the land up to their top, and low steps of four 25 cm rises lead up. It is the client's hand only: the server checks each place as before. Other way: a fixed world grid, which would forbid building at any angle to the land and move old bases off it.

**2026-12-27, the timber foundation is there from the start.** The land is not flat, so it and its steps come with the first camp instead of First Tools: they cost only planks and beams, which that camp makes by hand.
