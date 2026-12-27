"""The checker's own view of the content. Only load.py knows the files on disk."""
from dataclasses import dataclass, field

POWER = "$power"  # pseudo item: 1 unit = 1 kW for 1 second
VILLAGE = "from the villages: "  # begins the names of the processes that stand for goods the villages bring


@dataclass
class Item:
    id: str
    form: str = "solid"
    disposable: bool = False     # the player may destroy it
    sellable: bool = False
    used_by_player: bool = False  # goes into a machine slot, or heals: a use in itself
    stack: int = 0               # how many fill one place in a bag; 0 = never carried by hand


@dataclass
class Part:
    """Something the player builds: a machine or a piece of transport."""
    id: str
    build_cost: dict = field(default_factory=dict)
    always_useful: bool = False  # storage, transport, special buildings, better tiers, walls and alarms
    upkeep: frozenset = frozenset()  # items it goes on using


@dataclass
class Process:
    """Anything that turns items into items: a recipe in one machine, an extractor, a
    power source, or work by hand (machine is None)."""
    id: str
    machine: str | None
    seconds: float
    inputs: dict = field(default_factory=dict)
    outputs: dict = field(default_factory=dict)
    byproducts: frozenset = frozenset()
    power_kw: float = 0.0
    needs: frozenset = frozenset()  # unlock names, all required
    optional: bool = False       # found by exploring; the game must be finishable without it
    local: bool = False          # works in one country only, or only high up; always optional too
    resource: str | None = None  # the raw resource it takes from the world


@dataclass
class Goal:
    """A milestone, a research or a stage's final delivery. Paying `cost` unlocks `unlocks`."""
    id: str
    stage: str
    cost: dict
    unlocks: frozenset = frozenset()
    delivery: bool = False       # the great delivery that ends a stage; a small team brings a share


@dataclass
class Stage:
    id: str
    planned_hours: float


@dataclass
class Content:
    items: dict
    parts: dict                  # by unlock name, such as "machines/smelter"
    processes: dict
    stages: list                 # in play order
    goals: list                  # in play order
    start_unlocks: frozenset = frozenset()
    found_unlocks: frozenset = frozenset()   # only by exploring
    finds: list = field(default_factory=list)  # (stage number, unlock names), earliest first
    regions: dict = field(default_factory=dict)  # region id -> set of resource ids
    team_share: dict = field(default_factory=dict)  # players -> part of a great delivery they bring
    mounts: list = field(default_factory=list)  # (unlock name, metres per second, places)
    carts: frozenset = frozenset()           # unlock names of carts that drive by themselves
    fare: dict = field(default_factory=dict)  # "meal" or "drink" -> the items that are one
    fare_hours: float = 0.5                  # so long one meal or drink works
    walls: list = field(default_factory=list)  # (unlock name, {item: amount a day}), in the order they open
    village: dict = field(default_factory=dict)  # players -> goods the villages make for them: (more per milestone or delivery, from the start)
    brought: dict = field(default_factory=dict)  # the processes that stand for goods the villages bring
    village_machines: list = field(default_factory=list)  # per stage: as fast as so many machines they make each of them


@dataclass(frozen=True)
class Finding:
    level: str                   # "error", "warning" or "info"
    code: str
    subject: str
    text: str
