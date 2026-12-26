## The Debug window's calls section (BAS-17).

calls-section = Calls
calls-no-runtime = The app gave the shell no runtime: its calls are not listed
calls-idle = No call runs
calls-in-flight = { $n ->
    [one] { $n } call runs, oldest first:
   *[other] { $n } calls run, oldest first:
}
calls-row = { $name } ({ $kind }), { $seconds } s, try { $attempt }

## What of the saved state did not read at the start (CHR-72): one message on the bottom bar.

saved-reset = Did not read, so not used: { $what }. What was saved is kept.
saved-reset-more = Did not read, so not used: { $what } and { $n } more, named in the log. What was saved is kept.
saved-cut = The file with the saved state was cut short. What it lost is as at the last start.
# What was reset when the whole of it did not read: the panels, bars, density, colours.
saved-all-looks = the look and the panels
