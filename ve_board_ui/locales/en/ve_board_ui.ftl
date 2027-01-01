# The board's own texts; what is in its blocks and the names of the kinds come from the app.

edit = Edit
    .tooltip = Move, stretch, add and remove what is on this board. While editing, what is in the blocks takes no clicks.
done = Done
    .tooltip = Use what is on the board again; nothing moves then
undo = Undo
    .what = Takes back: { $deed }
    .none = nothing has changed yet.
redo = Redo
    .what = Does again: { $deed }
    .none = nothing was taken back.
revert = Back to the start
    .tooltip = Puts the board back to how it was when editing began. Undo takes this back.
    .none = the board is as it was when editing began.
add = Add
    .tooltip = Puts a new block on the board, in the first free place
add-here = Add a block here
fill = Fill the gaps
    .tooltip = Moves the blocks together and stretches them over what is free
    .free = blocks of this board stand freely. Only a grid has gaps to fill.
not-editing = the board is in use. Press Edit first.

settings = Settings of { $name }
settings-entry = Settings…
    .tooltip = What this block shows and does
    .none = { $name } has nothing to set.
remove = Remove { $name }
remove-entry = Remove
    .tooltip = Takes the block off the board; Undo brings it back
more = More for { $name }
    .tooltip = Its sizes, the lock and the order of drawing
size-entry = { $size }
    .tooltip = Makes the block this large; its neighbours make room
    .now = the block has this size now.
lock = Lock
    .tooltip = Keeps the block where it is: neither the hand nor a neighbour moves it
unlock = Unlock
    .tooltip = Lets the block move and change its size again
to-front = To the front
    .tooltip = Draws the block over all others
up = One up
    .tooltip = Draws the block over the next one above it
down = One down
    .tooltip = Draws the block under the next one below it
to-back = To the back
    .tooltip = Draws the block under all others
layer-grid = on a grid no block lies over another.

block-tip = Drag it anywhere to move it, pull a side or a corner to stretch it.
    .keys = Arrows move it, Shift and arrows stretch it, Enter opens its settings, Delete removes it.
    .places = Arrows move it, Shift and arrows stretch it, Tab goes to the next one. Esc gives up a move.
packed = This tile is too narrow for { $columns } columns, so the blocks are packed. Make it wider to move and stretch them.

size-cells = { $w } × { $h } cells
size-points = { $w } × { $h } pt
place-cells = { $name }, column { $x }, row { $y }, { $size }
place-points = { $name }, { $x } pt from the left, { $y } pt from the top, { $size }
place-locked = { $place }, locked

unknown-title = { $kind }
unknown = This version does not know this kind of block. It keeps its place and its data.
empty = Nothing is on this board yet
empty-use = Press Edit to put something on it.
empty-edit = Click a cell or press Add.
board = Board

note-traded = Trades places with { $name }
note-shrunk = { $name } gets smaller
note-gave-way = { $name } moves out of the way
note-held = { $name } is locked and does not move
note-elsewhere = That place is taken: it goes to the nearest free one
note-least = It gets no smaller than { $size }
note-edge = The board ends here
refused-no-block = There is no block { $id }
refused-unknown = This version does not know “{ $kind }”, so its size stays
refused-taken = There is a block { $id } already
refused-locked = { $name } is locked. Unlock it first.
refused-other-board = This does not go on this sort of board
refused-full = A board takes { $max } blocks. Remove one first.

did-add = add { $name }
did-remove = remove { $name }
did-move = move { $name }
did-stretch = stretch { $name }
did-set = change { $name }
did-lock = lock { $name }
did-unlock = unlock { $name }
did-layer = order of { $name }
did-fill = fill the gaps
did-page = size of the page
did-revert = back to the start

repair-renamed = The block “{ $was }” is called “{ $id }” now: its id was missing or taken.
repair-placed = The block “{ $id }” moved: its place was taken, too small or outside the board.
repair-columns = The board has { $to } columns now, not { $from }.
repair-row = A row is { $to } pt high now, not { $from } pt.
repair-page = The page is { $size } now, so that every block fits on it.
