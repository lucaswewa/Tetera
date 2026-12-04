"""Tetera's Python SDK (ADR-0028).

- `node` makes a function a node of a Tetera pipeline; `Image`, `Raw`, `float` and `dict` say
  what it takes and gives, and `Between` limits a parameter (P2.04c).
- `workflow` makes a function a workflow, which drives the microscope through an `Instrument`,
  or reads saved datasets (P3.02a′). A call that fails raises `InstrumentError`; once the run
  is cancelled, every call raises `Cancelled` (P2.06b).
- `artifacts` makes tables, images, shapes and more, which Tetera keeps (P2.07a″).
- `shm` maps the host's shared memory as NumPy arrays (P2.04a); `protocol` is the messages to
  and from the host, and `values` a step's inputs and outputs in them (P2.04b); `worker` is the
  program the host runs. A node's author needs none of these.
"""

__version__ = "0.1.0"

from . import artifacts
from .artifacts import ArtifactError
from .instrument import Frame, Instrument, InstrumentError, Position
from .nodes import Image, node
from .protocol import Cancelled
from .schema import Between
from .values import Raw
from .workflows import workflow

__all__ = [
    "ArtifactError",
    "Between",
    "Cancelled",
    "Frame",
    "Image",
    "Instrument",
    "InstrumentError",
    "Position",
    "Raw",
    "artifacts",
    "node",
    "workflow",
]
