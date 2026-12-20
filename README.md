# Spyrrow

`spyrrow` is a Python wrapper on the Rust project [`sparrow`](https://github.com/JeroenGar/sparrow).
It enables to solve 2D [Strip packing problems](https://en.wikipedia.org/wiki/Strip_packing_problem). 

The documentation is hosted [here](https://spyrrow.readthedocs.io/). 

## Installation

Spyrrow is hosted on [PyPI](https://pypi.org/project/spyrrow/).

You can install with the package manager of your choice, using the PyPI package index.

For example, with `pip`, the default Python package:
```bash
pip install spyrrow
```

## Fashion Marker fork: fixed placements and selvedges

This fork (`Coopstap/spyrrow`, branch `marker/constraints`, versions `0.9.0+marker.N`) builds
on a fork of sparrow that adds two optional constraints to `Item`. Both are keyword-only, and
items without them behave exactly as in spyrrow 0.9.0:

```python
item = spyrrow.Item(
    "front", shape, demand=3, allowed_orientations=[0, 180],
    fixed_placements=[(180.0, (150.0, 60.0))],  # (rotation, (x, y)): never moved
    selvedge=(0, "bottom"),                     # edge 0 lies on y = 0 for the other copies
)
assert {"fixed_placements", "selvedge"} <= set(spyrrow.__features__)
```

- A fixed copy is reported with `PlacedItem.fixed_index` (its index in `fixed_placements`) and
  exactly the given rotation and translation. Fixed copies are trusted: the caller keeps them
  apart from each other. The strip is always long enough to contain them.
- `selvedge=(edge, side)` keeps edge `edge` (point `edge` to point `edge + 1`) on the
  `"bottom"`, `"top"` or `"either"` strip edge, `min_items_separation` away from it. The edge
  must lie on the shape's convex hull, or up to 0.1 units inside it, and be made horizontal by
  an allowed orientation.
- Invalid input raises `ValueError`.

Wheels (abi3, CPython >= 3.11, Windows x64 and Linux x86_64) are attached to the fork's GitHub
Releases (`v0.9.0-marker.N` tags); they are not published to PyPI.

## Examples
```python
import spyrrow

rectangle1 = spyrrow.Item(
    "rectangle", [(0, 0), (1, 0), (1, 1), (0, 1), (0, 0)], demand=4, allowed_orientations=[0]
)
triangle1 = spyrrow.Item(
    "triangle",
    [(0, 0), (1, 0), (1, 1), (0, 0)],
    demand=6,
    allowed_orientations=[0, 90, 180, -90],
)

instance = spyrrow.StripPackingInstance(
    "test", strip_height=2.001, items=[rectangle1, triangle1]
)
config = spyrrow.StripPackingConfig(early_termination=False,total_computation_time=60,num_wokers=3,seed=0)
sol = instance.solve(config)
print(sol.width) # 4.0 +/- 5%
print(sol.density)
print("\n")
for pi in sol.placed_items:
    print(pi.id)
    print(pi.rotation)
    print(pi.translation)
    print("\n")
```

## Progress Monitoring

You can monitor the solver's progress in real time using a `ProgressQueue`.
Since `solve()` releases the GIL internally, the main thread is free to drain
the queue while the solver runs:

```python
import threading
import spyrrow

# ... set up instance and config ...

queue = spyrrow.ProgressQueue()
result = [None]

def run():
    result[0] = instance.solve(config, progress=queue)

thread = threading.Thread(target=run)
thread.start()
while thread.is_alive():
    for report_type, solution in queue.drain():
        print(f"{report_type.phase_name()}: width={solution.width:.1f}, density={solution.density:.1%}")
    thread.join(timeout=0.5)

solution = result[0]
```

Each report includes a `ReportType` enum value (`ExplFeas`, `ExplInfeas`, `ExplImproving`,
`CmprFeas`, `Final`) along with a full `StripPackingSolution` containing width, density,
and placed items. Use `report_type.phase_name()` for a grouped label ("exploring",
"compressing", "final") or match on the specific variant for finer control.

## Contributing

Spyrrow is open to contributions.
The first target should be to reach  Python open sources packages standards and practices. 
Second, a easier integration with the package `shapely` is envsionned.

Please use GitHub issues to request features. 
They will be considered relative to what is already implemented in the parent library `sparrow`. 
If necessary, they can be forwarded to it. 
