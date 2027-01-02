"""The lever that shows how the machine does, where people come by: see parts/works.py."""
from parts.works import lever


def make():
    lever(-0.18, -4.25, z=0.2, big=0.8)
