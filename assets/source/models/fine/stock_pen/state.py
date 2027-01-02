"""The lever that shows how the machine does, where people come by: see parts/works.py."""
from parts.works import lever


def make():
    lever(-3.74, -3.93, z=0.1, big=1.2)
