API
===

Public API of `spyrrow`

.. autoclass:: spyrrow::Item

.. autoclass:: spyrrow::StripPackingInstance
    :members: solve, to_json_str

.. autoclass:: spyrrow::StripPackingConfig

.. autoclass:: spyrrow::StripPackingSolution

.. autoclass:: spyrrow::PlacedItem
Module attributes
-----------------

``spyrrow.__version__``: the package version (``0.9.0+marker.N`` in the Fashion Marker fork).

``spyrrow.__features__``: optional solver features of this build, ``["fixed_placements", "selvedge"]``.
