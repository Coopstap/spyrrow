"""Fixed placements and selvedges (fork features)."""

import math

import pytest
import spyrrow

TRIANGLE = [(0.0, 0.0), (30.0, 0.0), (15.0, 20.0)]  # edge 0 is the base
RECTANGLE = [(0.0, 0.0), (30.0, 0.0), (30.0, 15.0), (0.0, 15.0)]
HEIGHT = 60.0


def config(seconds=4, separation=None):
    return spyrrow.StripPackingConfig(
        early_termination=True,
        total_computation_time=seconds,
        num_workers=2,
        seed=0,
        min_items_separation=separation,
    )


def placed_points(shape, placed):
    sin, cos = math.sin(math.radians(placed.rotation)), math.cos(math.radians(placed.rotation))
    tx, ty = placed.translation
    return [(x * cos - y * sin + tx, x * sin + y * cos + ty) for x, y in shape]


def test_features():
    assert set(spyrrow.__features__) == {"fixed_placements", "selvedge"}
    assert "+marker" in spyrrow.__version__


def test_positional_calls_still_work():
    item = spyrrow.Item("r", RECTANGLE, 2, [0, 90])
    assert item.fixed_placements is None and item.selvedge is None
    assert "fixed_placements" not in item.to_json_str()
    assert spyrrow.Item("r", RECTANGLE, 2, None).allowed_orientations is None


def test_fixed_placements_are_exact_and_numbered():
    fixed = [(90.0, (100.0, 5.0)), (0.0, (0.0, 0.0))]
    rect = spyrrow.Item("rect", RECTANGLE, 4, [0, 90, 180, 270], fixed_placements=fixed)
    tri = spyrrow.Item("tri", TRIANGLE, 3, [0, 180])
    sol = spyrrow.StripPackingInstance("fixed", HEIGHT, [rect, tri]).solve(config())

    rects = [p for p in sol.placed_items if p.id == "rect"]
    assert len(rects) == 4 and len(sol.placed_items) == 7
    by_index = {p.fixed_index: p for p in rects if p.fixed_index is not None}
    assert set(by_index) == {0, 1}
    for index, (rotation, translation) in enumerate(fixed):
        assert by_index[index].rotation == pytest.approx(rotation, abs=1e-6)
        assert by_index[index].translation == pytest.approx(translation, abs=1e-6)
    # The strip contains the fixed rectangle standing at x = 100 - 15 .. 100.
    assert sol.width >= 100.0
    assert all(p.fixed_index is None for p in sol.placed_items if p.id == "tri")


def test_all_copies_fixed():
    rect = spyrrow.Item("rect", RECTANGLE, 1, [0], fixed_placements=[(0.0, (10.0, 10.0))])
    sol = spyrrow.StripPackingInstance("one", HEIGHT, [rect]).solve(config(2))
    [placed] = sol.placed_items
    assert placed.fixed_index == 0 and placed.translation == pytest.approx((10.0, 10.0))


@pytest.mark.parametrize(
    ("side", "orientations", "separation"),
    [
        ("bottom", [0, 180], None),
        ("top", [0, 180], None),
        ("either", [0, 180], None),
        ("either", [0, 180], 2.0),
        ("bottom", None, None),  # free rotation: the solver uses the edge's own rotations
    ],
)
def test_selvedge_edges_lie_on_the_strip_edge(side, orientations, separation):
    tri = spyrrow.Item("tri", TRIANGLE, 4, orientations, selvedge=(0, side))
    rect = spyrrow.Item("rect", RECTANGLE, 4, [0, 90, 180, 270])
    sol = spyrrow.StripPackingInstance("selvedge", HEIGHT, [tri, rect]).solve(config(separation=separation))

    gap = separation or 0.0
    triangles = [p for p in sol.placed_items if p.id == "tri"]
    assert len(triangles) == 4
    for placed in triangles:
        (_, y0), (_, y1), _ = placed_points(TRIANGLE, placed)
        on_bottom = abs(y0 - gap) < 0.01 and abs(y1 - gap) < 0.01
        on_top = abs(y0 - (HEIGHT - gap)) < 0.01 and abs(y1 - (HEIGHT - gap)) < 0.01
        assert {"bottom": on_bottom, "top": on_top, "either": on_bottom or on_top}[side], placed


def test_fixed_and_selvedge_together():
    tri = spyrrow.Item(
        "tri", TRIANGLE, 3, [0, 180], fixed_placements=[(0.0, (50.0, 20.0))], selvedge=(0, "bottom")
    )
    sol = spyrrow.StripPackingInstance("both", HEIGHT, [tri]).solve(config(3))
    fixed = [p for p in sol.placed_items if p.fixed_index == 0]
    assert len(fixed) == 1 and fixed[0].translation == pytest.approx((50.0, 20.0))
    for placed in sol.placed_items:
        if placed.fixed_index is None:
            (_, y0), (_, y1), _ = placed_points(TRIANGLE, placed)
            assert abs(y0) < 0.01 and abs(y1) < 0.01


@pytest.mark.parametrize(
    "kwargs",
    [
        dict(fixed_placements=[(0.0, (0.0, 0.0))] * 3),  # more than the demand
        dict(fixed_placements=[(45.0, (0.0, 0.0))]),  # rotation not allowed
        dict(fixed_placements=[(0.0, (math.nan, 0.0))]),
        dict(selvedge=(3, "bottom")),  # no such edge
        dict(selvedge=(0, "left")),
    ],
)
def test_invalid_items_raise(kwargs):
    with pytest.raises(ValueError):
        spyrrow.Item("tri", TRIANGLE, 2, [0, 180], **kwargs)


@pytest.mark.parametrize(
    "item",
    [
        # outside the strip
        lambda: spyrrow.Item("r", RECTANGLE, 1, [0], fixed_placements=[(0.0, (0.0, 50.0))]),
        # only rotations 90/270 allowed: the base is never horizontal
        lambda: spyrrow.Item("t", TRIANGLE, 2, [90, 270], selvedge=(0, "bottom")),
        # 0 puts the base at the bottom, never at the top
        lambda: spyrrow.Item("t", TRIANGLE, 2, [0], selvedge=(0, "top")),
    ],
)
def test_invalid_for_the_strip_raises_on_solve(item):
    instance = spyrrow.StripPackingInstance("bad", HEIGHT, [item()])
    with pytest.raises(ValueError):
        instance.solve(config(1))


def bowed(depth):
    """A straight bottom side split into edges 0..2, with point 1 `depth` below edge 2."""
    return [(0.0, 0.0), (10.0, -depth), (20.0, 0.0), (30.0, 0.0), (30.0, 15.0), (0.0, 15.0)]


def test_selvedge_edge_may_lie_up_to_0_1_inside_the_hull():
    shape = bowed(0.05)
    item = spyrrow.Item("b", shape, 4, [0, 180], selvedge=(2, "either"))
    sol = spyrrow.StripPackingInstance("bowed", HEIGHT, [item]).solve(config(2))
    assert len(sol.placed_items) == 4
    for placed in sol.placed_items:
        ys = [y for _, y in placed_points(shape, placed)[2:4]]
        on_bottom = all(-0.01 <= y <= 0.11 for y in ys)
        on_top = all(-0.01 <= HEIGHT - y <= 0.11 for y in ys)
        assert on_bottom or on_top, placed


def test_selvedge_edge_further_inside_the_hull_is_rejected():
    item = spyrrow.Item("b", bowed(0.3), 2, [0, 180], selvedge=(2, "either"))
    with pytest.raises(ValueError, match="convex hull"):
        spyrrow.StripPackingInstance("bowed", HEIGHT, [item]).solve(config(1))


def test_concave_edge_is_rejected():
    # Edge 2 ((20,8)->(8,8)) is inside the L-shape's convex hull: never on a strip edge.
    l_shape = [(0, 0), (20, 0), (20, 8), (8, 8), (8, 20), (0, 20)]
    instance = spyrrow.StripPackingInstance(
        "l", HEIGHT, [spyrrow.Item("l", l_shape, 2, [0, 90, 180, 270], selvedge=(2, "either"))]
    )
    with pytest.raises(ValueError):
        instance.solve(config(1))


def test_selvedge_uses_the_angles_of_a_rotation_step():
    tri = spyrrow.Item("tri", TRIANGLE, 4, None, rotation_step=180.0, selvedge=(0, "either"))
    sol = spyrrow.StripPackingInstance("stepped", HEIGHT, [tri]).solve(config(2))
    assert len(sol.placed_items) == 4
    for placed in sol.placed_items:
        (_, y0), (_, y1), _ = placed_points(TRIANGLE, placed)
        assert max(abs(y0), abs(y1)) < 0.01 or max(abs(y0 - HEIGHT), abs(y1 - HEIGHT)) < 0.01

    with pytest.raises(ValueError, match="not an allowed orientation"):
        spyrrow.Item("tri", TRIANGLE, 1, None, rotation_step=180.0, fixed_placements=[(90.0, (0.0, 0.0))])


def test_constrained_copies_are_never_mirrored():
    # A right triangle: a mirrored copy would also fit the bottom edge.
    shape = [(0.0, 0.0), (30.0, 0.0), (0.0, 20.0)]
    item = spyrrow.Item(
        "t", shape, 5, [0, 180], 90.0, fixed_placements=[(0.0, (40.0, 20.0))], selvedge=(0, "either")
    )
    sol = spyrrow.StripPackingInstance("mirror", HEIGHT, [item]).solve(config(2))
    assert len(sol.placed_items) == 5
    assert not any(placed.reflected for placed in sol.placed_items)


@pytest.mark.parametrize("constraint", [dict(fixed_placements=[(0.0, (0.0, 0.0))]), dict(selvedge=(0, "bottom"))])
def test_warm_start_and_sparrow_export_reject_constraints(constraint):
    free = spyrrow.StripPackingInstance("free", HEIGHT, [spyrrow.Item("tri", TRIANGLE, 2, [0, 180])])
    start = free.solve(config(1))
    instance = spyrrow.StripPackingInstance(
        "constrained", HEIGHT, [spyrrow.Item("tri", TRIANGLE, 2, [0, 180], **constraint)]
    )
    with pytest.raises(ValueError, match="initial_solution"):
        instance.solve(config(1), initial_solution=start)
    with pytest.raises(ValueError, match="sparrow JSON"):
        instance.to_sparrow_json_str()
