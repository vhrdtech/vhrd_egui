# The layered diagram's own texts; everything else on it comes from the app.

canvas = { $title }: { $nodes ->
    [one] { $nodes } node
   *[other] { $nodes } nodes
}, { $edges ->
    [one] { $edges } edge
   *[other] { $edges } edges
}, { $frames ->
    [one] { $frames } frame
   *[other] { $frames } frames
}
canvas-title = diagram
fit = Fit
    .tooltip = Show the whole diagram and follow it (double click on the background)
zoom = { $percent } %
    .tooltip = Scroll or pinch to zoom, drag to pan
fold = Fold { $title }
unfold = Open { $title }
fold-tooltip = Shows the title only; its edges stay
unfold-tooltip = Shows its rows and ports

share = { $percent } % done
switch = Switch in { $edge }
switch-closed = closed
switch-open = open
switch-unknown = not known
switch-close = Close
switch-break = Open
switch-does-open = Click to open it
switch-does-close = Click to close it
switch-does-choose = Click to choose a position

problems = { $n ->
    [one] { $n } problem in the diagram's data
   *[other] { $n } problems in the diagram's data
}
problem-duplicate-node = a second node { $id } is left out
problem-duplicate-frame = a second frame { $id } is left out
problem-duplicate-port = node { $node } has a second port { $port }, which is left out
problem-duplicate-edge = a second edge { $edge } is left out
problem-unknown-node = edge { $edge } is left out: there is no node { $node }
problem-unknown-port = edge { $edge } ends at the title: there is no port { $port }
problem-unknown-frame = node { $node } stands outside: there is no frame { $frame }
problem-misplaced-frame = frame { $id } stands outside: its parent is missing, inside it, or { $max } frames deep
problem-too-many-nodes = { $n } nodes over the limit of { $max } are left out
problem-too-many-edges = { $n } edges over the limit of { $max } are left out
problem-too-many-frames = { $n } frames over the limit of { $max } are left out
problem-too-many-lines = node { $id } shows its first { $max } rows and ports only
problem-crowded = { $n } edges are left out: their ways through the diagram take too much room
