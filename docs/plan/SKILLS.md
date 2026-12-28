# The skill web

How the parts hang together. Why it is so stands in [decisions/depth.md](../decisions/depth.md), the format of the numbers in [FORMAT.md](../../tools/content-format/FORMAT.md).

| Word | Means | In the code |
| --- | --- | --- |
| branch | one of six things that people practise: fighting, farming, building, defending, exploring, tinkering | `BRANCHES` in `crates/content` |
| practice | what somebody has done in a branch; it opens ranks | `Learner.practice`, balance `skill_for_*` |
| rank | how far a branch is open, 0 to 8 | `skill_rank_1` to `skill_rank_8` |
| ring | how far out a skill lies, 1 to 5; from what it needs, or `ring` | `Content::weave` |
| crossing | a skill between two branches; it needs one of each and grows with both | `with` |
| keystone | a skill of ring 5; each branch has two that exclude each other, with a gain and a loss | `not_with` |
| grade | how far a skill has grown while it was worn, 0 to 3 | `Grown`, `skill_grade_1` to `skill_grade_3` |

A player wears at most `skill_most` skills, of each branch no more of its own than its rank (crossings aside), and gives any of them back at home, unless another one still hangs on it. What a skill has grown stays, also after it was given back.

## From a skill into the game

1. `Content::weave` works out rings and refuses a web in which something hangs on itself.
2. `World::set_skill` checks branch, rank, stage, what it needs (`needs`, and one of each group of `one_of`) and `not_with`.
3. Practice comes from what players do (`World::practise`). The same call lets every worn skill of that branch grow (`grow_skills` in `crates/world/src/grown.rs`).
4. A skill gives up to four kinds of things: an `Ability` (`able`), percentages like a trade (`knack`, more with every grade by `grows`), balance numbers that are different for this player alone (`tunes`), and recipes that they make by hand (`by_hand`, `later` with a grade).

**A rule that reads a balance number a skill may tune asks `World::number_of(player, name, …)`, not `number`.** The client asks `View::own_number`, which works out the same from its own skills and grades in the team news. Whoever adds `tunes` for another number has to change the place that reads it, and add a test to `crates/world/tests/skill_web.rs`.

## The page

`crates/screens/src/skills.rs` answers what the web looks like for this player: ring, reason why a skill can't be learned yet, what it gives at each grade, the shortest way to it. `crates/menus/src/screens/skills.rs` draws it as a wheel: branches are sectors, crossings lie on the borders, keystones outside. What is learned is a real picture, the rest are lines of light. Positions follow from branch and ring alone, so another skill in the file needs nothing here but a picture that no other skill has (`like`).

## Adding a skill

In `content/source/skills.json`: a number never used before, a branch, what it needs, its own `like`. Then `sh content/check_all.sh`. A new ability also needs a place in `Ability` (`crates/content/src/types.rs`), its rule in the simulation and a test there.
