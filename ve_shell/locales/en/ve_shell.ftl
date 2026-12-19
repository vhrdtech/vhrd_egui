## The Debug window's calls section (BAS-17).

calls-section = Calls
calls-no-runtime = The app gave the shell no runtime: its calls are not listed
calls-idle = No call runs
calls-in-flight = { $n ->
    [one] { $n } call runs, oldest first:
   *[other] { $n } calls run, oldest first:
}
calls-row = { $name } ({ $kind }), { $seconds } s, try { $attempt }
