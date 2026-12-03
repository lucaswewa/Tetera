"""Tetera's Python SDK (ADR-0028).

- `node` makes a function a node of a Tetera pipeline; `Image`, `Raw`, `float` and `dict` say
  what it takes and gives, and `Between` limits a parameter (P2.04c).
- `workflow` makes a function a workflow, which drives the microscope through an `Instrument`.
  A call that fails raises `InstrumentError`; once the run is cancelled, every call raises
  `Cancelled` (P2.06b).
- `shm` maps the host's shared memory as NumPy arrays (P2.04a); `protocol` is the messages to
  and from the host, and `values` a step's inputs and outputs in them (P2.04b); `worker` is the
  program the host runs. A node's author needs none of these.
"""

__version__ = "0.1.0"

from .instrument import Frame, Instrument, InstrumentError, Position
from .nodes import Image, node
from .protocol import Cancelled
from .schema import Between
from .values import Raw
from .workflows import workflow

__all__ = [
    "Between",
    "Cancelled",
    "Frame",
    "Image",
    "Instrument",
    "InstrumentError",
    "Position",
    "Raw",
    "node",
    "workflow",
]
