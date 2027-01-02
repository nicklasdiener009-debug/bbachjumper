# Saves

None of these is a decision of the person.

**2026-12-22, one flush is one batch with one checksum.** After a power cut any sector of the last flush may be missing while later ones are there. With a checksum per record that looked like damage in the middle, and the world refused to open. Now only the last batch can be incomplete, and it was never promised to anybody. Other way: skip damage always, which would hide lost play.

**2026-12-22, going back is the operator's choice and deletes nothing.** The old files are renamed, because replaying them later would bring back what was dropped. Other way: cut the logs, which can't be undone.

**2026-12-22, a full disk stops saves before it stops play.** A failed save gives its space back and the log goes on. Only when the log itself can't grow the server stops. There is no warning before the disk is full: the standard library can't ask for the free space.

**2026-12-22, a layout is checked with the content of its day.** Beside each kept save lies the content that it was made with. With today's content the bytes change whenever somebody adds an item, and nobody could tell that from a changed layout. If the format of the content changes so much that the old copy can't be read, another save is recorded. Other way: a small content made only for the test. It would have to be kept up by hand and could not hold a whole game.

**2026-12-22, each section has its own version, and version 1 is fixed from now on.** One number for all would ask for an upgrade of everything after every change. Layouts could still change in place until the first release, but then the way that saves the worlds of players would be tried for the first time when it matters.

2026-12-23: When a player or operator accepts a replay that comes out differently (after a crash and an update), that holds for the rounds of expeditions as for the home world; before, a running round was given up. Once a trip to a round has ended, it is still given up: the replay could hold goods that are home already. The copy kept beside a world before such a replay takes the folders inside too, the rounds and their ledger.

2026-12-26: Older saves stay, further apart the longer ago (`.older`). Five saves cover 25 minutes, and a fault that spoils a world is often noticed later. Time is counted in steps of play, so the folder needs no clock and days off don't use anything up. Fewer than twenty files for a world of 1,000 hours. Other way: one per day. That needs a clock and grows without end. They are only used when somebody goes back, because the logs after them are gone: hours of play would be lost, and that is a choice of the player ("Rescue the world").

2026-12-26: The list of the player's worlds is written twice (`worlds.json`, `worlds.second.json`). It holds the only proof of who owns a world. A damaged first one is kept as `worlds.damaged.json`.

2026-12-26: The check compares the content with main, not only with the kept saves. Three merges had taken something out that a world could hold (`false_heart`, two openings of the cart stop, three recipes); no kept save had it, so nothing turned red.

2026-12-26: A player can take a healthy world back to an older save from the menu (My worlds, "Older saves"). The whole folder is copied beside it first, as with "Rescue the world", and the button asks twice, because it holds for everybody in the world. The list says how much play ago, not the hour: the save knows only that, and the date comes from the file.

2026-12-26: The owner of a world hears that it can't be saved, and again every five minutes of play while it lasts. The log goes on, so nothing is lost yet, but only until it can't grow either. A disk that is full when a world is opened is called that, and "Rescue the world" is not offered: nothing is damaged.

2026-12-26: The blueprints are kept twice, as the list of worlds is (`crates/client-lib/src/twice.rs`). Before, a damaged file was left alone, and the player could neither use nor save blueprints any more.

2026-12-26: A player can rename and delete a world of their own (My worlds, "Manage"). A deleted one stays in its folder and in the list for 7 days on which the game is started, and can be brought back; it goes for good earlier only when asked twice more. A day counts once per start, whatever the clock says: a wrong clock, or a holiday, must not cost a world. The folder is removed only after the book says so, because a world in the book without its folder would begin anew. One that can't be removed is tried again at the next start.

2027-01-01: Going back keeps the saves of before the chosen moment, as older ones. Before, they were set aside with all the rest, so a player who had not gone back far enough could go no further. They lose their logs, because replaying those would bring back what was dropped. Going back behind a trip is safe: the number of a trip holds the epoch, which rises at every start, and only a home that knows of a trip takes its goods from the ledger. A test goes back to before, during and after one.

2027-01-01: The world is saved just before something big: six or more things taken down at once, or somebody sent out. At most once a minute of play, so that these saves don't push the others out. Other way: a list of their own beside the five. That would be a second set of rules for the same files. Only what stands and belongs to the team counts, so naming things that aren't there makes no save. A teammate who means harm can still bring one about each minute, as they can also tear the base down; the older saves and the owner's right to send them out are the help against that. The list to go back to shows such a save also when it is less than a minute old.

2027-01-02: The newest four older saves stay, whatever their age. Thinning kept only one of the last half hour, so after going back the next save deleted most of those that one could have gone back to further. The price is the disk space of four more saves.

2027-01-02: A private home writes down which land it was begun on (save section 90, the hash of the map pack). When the map of now is another, the host is told in a sentence and the world opens as before: refusing would lock every home after each change of the map, as long as the older packs aren't kept. Still missing for a land of its own for each home: the shelf of variants, the generator's version and seed in the pack, and choosing the pack by what the save says.

2027-01-02: A new private world takes one land from the shelf of tested variants, chosen by its seed, and marks its save as made on one (section 96). Unlike the shared land, such a world never opens on another pack, because its buildings would stand on other ground. Still missing: the generator's version and seed in the pack.
