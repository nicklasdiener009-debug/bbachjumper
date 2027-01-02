"""The lever that shows how the machine does, where people come by: see parts/works.py."""
from parts.works import lever


def make():
    lever(2.76, -4.03, z=0.2, big=1.2)
