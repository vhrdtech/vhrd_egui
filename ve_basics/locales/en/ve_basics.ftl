## calls::status: a promise in the house style (BAS-17).

calls-running = { $label }, { $seconds } s
calls-running-count = { $label }, { $done } of { $total }, { $seconds } s
calls-running-done = { $label }, { $done }, { $seconds } s
calls-running-step = { $label }: { $step }, { $seconds } s
calls-retrying = { $label }: trying again in { $seconds } s, try { $attempt }
calls-failed = { $label } failed: { $reason }
calls-timed-out = no answer within { $seconds } s, after { $attempts ->
    [one] { $attempts } try
   *[other] { $attempts } tries
}
calls-full = not started: { $max } calls already run
calls-lost = the call ended without an answer
calls-retry = Retry
    .tooltip = Run “{ $label }” again
    .disabled = “{ $label }” runs once only: start it again where it was started
