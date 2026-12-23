API
===

Public API of `spyrrow`.

Problem definition
------------------

.. autoclass:: spyrrow.Item
    :members:

.. autoclass:: spyrrow.StripPackingInstance
    :members:

Configuration
-------------

.. autoclass:: spyrrow.StripPackingConfig
    :members:

Solution
--------

.. autoclass:: spyrrow.StripPackingSolution
    :members:

.. autoclass:: spyrrow.PlacedItem
    :members:

Progress monitoring
-------------------

.. autoclass:: spyrrow.ProgressQueue
    :members:

.. autoclass:: spyrrow.ReportType
    :members:

.. autoclass:: spyrrow.OptimizationPhase
    :members:

Detailed progress events, returned by :meth:`ProgressQueue.drain_events` for a queue created with ``detailed=True``:

.. autoclass:: spyrrow.PhaseEvent
    :members:

.. autoclass:: spyrrow.SeparationProgressEvent
    :members:

.. autoclass:: spyrrow.SeparationResultEvent
    :members:

.. autoclass:: spyrrow.CompressionProgressEvent
    :members:

Module attributes
-----------------

``spyrrow.__version__``: the package version (``0.10.0+marker.N`` in the Fashion Marker fork).

``spyrrow.__features__``: optional solver features of this build, ``["fixed_placements", "selvedge"]``.
