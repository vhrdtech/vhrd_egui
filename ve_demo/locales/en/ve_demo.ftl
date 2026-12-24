## The translations page (I18N-1).

i18n-intro = The texts on this page come from ve_demo's Fluent files. The pseudo-language shows which texts go through them: those are accented, the rest stay plain.
i18n-language = Language
    .tooltip = The language of every text from the files, in the whole app
i18n-pseudo =
    .tooltip = English with accented letters and doubled vowels, to find texts outside the files and labels that clip
i18n-tag =
    .tooltip = Language tag { $tag }
i18n-units = Unit symbols
    .tooltip = Which symbols formatted values carry
i18n-units-language = The language's own
    .tooltip = Russian shows мВ, English mV
i18n-units-latin = Latin
    .tooltip = SI symbols in Latin letters (mV) in every language
i18n-count = Hidden items
    .tooltip = The number the plural message below is formatted with
i18n-hidden-n = { $n ->
    [one] { $n } more item
   *[other] { $n } more items
}
i18n-quit = Quit { -app-name }?
i18n-close = Close this { -widget }
i18n-generation = Generation { $generation }
    .tooltip = Moves with every switch of the language or the unit symbols; caches of measured text measure again

## The calls page (BAS-17).

calls-intro = A simulated device behind promises: its calls run on a runtime, never in a frame, and each answer asks for a frame. Windows › Debug › Calls lists the calls in flight.
calls-answer-after = Answer after
    .tooltip = How long the device takes to answer each try of a call
calls-busy-tries = Busy tries
    .tooltip = How many tries of each call the device answers busy; reads and the download try again by themselves, commands do not
calls-refuse = Refuse every call
    .tooltip = The device refuses every call; another try fails the same, so only Retry runs it again
calls-busy = the device is busy
calls-refused = the device refused the call
calls-reading = Reading
    .tooltip = The temperature, read every 3 s and again after each command
calls-reading-label = Reading the temperature
calls-temperature = { $degrees } °C
calls-no-reading = No reading yet
calls-warm = Warm by 0.5 °C
    .tooltip = Send a command that warms the device; its answer reads the temperature again at once
    .full = Not sent: two commands wait for their answers already
calls-warm-label = Warming
calls-download = Download
    .tooltip = A long call that tells its progress
calls-download-label = Downloading the log
calls-download-start = Download the log
    .tooltip = Download the device's log, 48 MiB; it takes the answer time in all
    .running = A download runs already: cancel it or wait for it
calls-download-cancel = Cancel
    .tooltip = Drop the download: the call stops on the runtime
    .idle = No download runs
calls-downloaded = Downloaded { $mib } MiB
calls-warm-failed = Warming failed: { $reason }. Send it again with the button.
calls-unavailable = No runtime for calls: { $reason }

## The report page (PLT-27).

report-draft = Report a bug
    .tooltip = The window of a bug report on a made-up capture
report-outside = From outside
    .tooltip = The file saved last, opened as a report that somebody else sent
report-recorded = Recorded data in the picture
    .tooltip = Off: the wave is blank in the picture
report-terminal = Terminal text in the picture
    .tooltip = On: the terminal is in the picture as it is on the screen
report-context = Context
report-samples = Recorded data as text
report-log = Last log lines
report-issue = An app opens this address in the browser now: { $address }
report-saved = An app saves { $name } now. "From outside" shows it read back.
