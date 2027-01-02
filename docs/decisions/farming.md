# Fields and food

2026-12-23. Keep Farmsteads on their existing deposits. A Bedded Field takes trays made by hand or in another bed. A dry row trades compost and time for independence from pipes. Irrigation supports all three crops, and mulching uses less water per harvest. Growth follows the season of the factory tick, including partway through a planting. The Stock Pen takes feed for each kind of animal or bait for its traps. A Copper Kitchen takes the harvest and sends meals to players or to packing lines. The usual recipe, work, inventory and fare records keep these choices across saves. Tea lets the server show the drinker a recent track using a temporary point, leaving the team's map and animal behaviour alone.

**2026-12-26, living fields.** A bed remembers what grew in it, so a farm is laid out and not only fed. Its ground has
three strengths, and each crop feeds on one and restores another in a ring: peas take bloom and give leaf, squash takes
leaf and gives root, turnips take root and give bloom. The same crop again and again ends at 60% of the usual pace;
beds side by side with different crops, or crops in turn, stay strong, and rich ground reaches 140%. New ground is at
100%, so nothing changes for a farm on the day it is loaded. Compost in the recipe restores all three, a Stock Pen
beside a bed dungs it while its animals work, and hives help the seed learn twice as fast. Each bed keeps its own seed
of every crop: rich ground teaches it to bear faster, poor ground or a hard season to endure, 30 steps in all and never
both in full, and beds side by side with the same crop learn from the better one.

What a harvest does counts from the next field day (every 240 s), for all beds of a site at once, so the order of the
beds doesn't matter and a bed has one pace in between. Beds and pens of one team up to 3 m apart find each other by
themselves (`crates/world/src/aid.rs`), also in worlds from before; `SiteChange::Beside` tells the players' own
simulations. Tried and dropped: letting a bed hold several crops in turn like the Pattern Loom, because every bed in
an old save would then be read wrongly. All numbers are balance data (`soil_*`, `field_*`, `dung_*`, `bees_*`).

**2027-01-02, a plot before the farmstead.** A Garden Plot comes with The First Field. It needs no shaft and no power:
one sows barley, flax or blackberries with two sticks and gathers several times as much ten minutes later, so a team
can grow its own without a village. It is a plain 0 W crafter, so saves, both players and the screens treat it like
any machine. It is far slower than a Farmstead, and the planned hours still hold.
