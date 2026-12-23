# The terminal's own texts; everything on its screen comes from the program behind it.

screen = Terminal

## The search bar.

search = Search the terminal
    .tooltip = Goes through the screen and the rows above it. The pattern is a regular expression; upper and lower case are the same until it holds a capital.
search-hint = Search
search-older = Older
    .tooltip = Goes up to the match before.
search-newer = Newer
    .tooltip = Goes down to the match after.
search-close = Close
    .tooltip = Closes the search; the keyboard goes back to the terminal.
search-off = there is no pattern. Type what to look for.
search-keys = Enter finds older rows, Shift+Enter newer ones.
search-running = Searching the rows above.
search-nothing = Nothing found.
# $why is the parser's own reason, in English.
search-bad = Not a pattern: { $why }
search-too-long = longer than { $max } bytes
# 1 is the newest match.
search-count = { $at } of { $of }, from the newest
search-many = More than { $max } matches
search-all = { $of ->
        [one] { $of } match
       *[other] { $of } matches
    }

## A link under the pointer.

link-web = Web address
link-click = A click opens it.
# The program behind the screen takes the mouse for itself.
link-shift = The program takes the mouse: Shift and a click open it.
link-gone = It no longer exists.
