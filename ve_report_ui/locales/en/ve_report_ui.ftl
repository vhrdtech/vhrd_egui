# The window of a bug report. A reason why something is off starts in lower case: "Off: " stands before it.

intro = These parts, and nothing else, are in the report. Nothing leaves the app until you press a button below.
# What no switch takes out.
always = Always in it: { $app } { $version } ({ $commit }), { $time }.

## The parts.

part =
    .tooltip = In the report or out of it.
words = What happened
words-title = Title
words-text = Your words
words-hint = What did you do, what did you expect, what came instead?
# $by is who filled the text in: an agent's name.
words-by = Written by { $by }. Change it as you like.
# In the report itself, for who reads it.
words-title-by = Title written by { $by }
words-name-by = { $name } (written by { $by })
hidden-characters = It has characters that do not show. With them made visible:
picture = Picture
versions = Versions
contact = How to reach you
contact-label = Your address
contact-note = Only if you want an answer.
contact-hint = Mail address or anything else

# $n is all lines, $out those that were taken out.
lines-note = { $n ->
        [one] { $n } line
       *[other] { $n } lines
    }, { $out } taken out. A click on a line takes it out, another one brings it back.
line-in = In the report
    .tooltip = A click takes this line out.
line-out = Not in the report
    .tooltip = A click brings this line back.
own-note = Data of the app, { $n } bytes. This is what it says:

## The picture.

picture-size = Picture, { $width } × { $height } pixels
    .full = A click shows it in full size.
    .fit = A click fits it to the width.
picture-drawing = The picture is being drawn.
# $why is the reason in English.
picture-failed = No picture in the report: { $why }
picture-again = Draw it again
    .tooltip = Asks the app for the picture once more.
picture-broken = The picture cannot be shown: { $why }

## The ways out.

issue = Open a GitHub issue
    .tooltip = The page's address carries the title, your words and the versions, so GitHub gets these three when the page opens.
    .note = Public. You submit it there. The report is saved and shown, to drop into the issue.
send = Send privately
    .tooltip = Sends the parts that are on, as shown here, over an encrypted connection.
    .note = Only to the developer. You get a receipt number.
    .running = Sending…
    .waits = the report is on its way. Wait for the answer.
    .done = this report is sent. Open a new one to send more.
save = Save as a file…
    .tooltip = One zip with the parts that are on. It opens again in the app.
    .note = To mail or keep. It opens again in the app.
way-off = Off: { $why }
off-no-inbox = there is no inbox for private reports yet. Save the file or open an issue.
off-browser = a browser cannot send it there. Save the file or open an issue.
off-drawing = the picture is still being drawn. Wait for it or switch the picture off.
off-unseen = { $part } changed and was not on the screen since. Scroll to it and read it.
off-changed = the report changed just now. Read it again; the button comes back in 2 seconds.
off-nothing = nothing is in the report. Switch a part on.

## What came of it.

sent = Sent. Receipt number { $receipt }
saved = Saved as { $path }
not-saved = Not saved: { $why }. Nothing is lost; save it in another place.
# $why is the reason in English, with the part's id.
not-packed = The report cannot be made, so nothing left: { $why }. Switch that part off or take lines out.
failed-offline = Not sent: no connection. Nothing is lost; save it as a file, or press again later.
failed-silent = No answer in time. It may have arrived. Nothing is lost; save it as a file, or press again.
failed-broken = The connection broke. It may have arrived. Nothing is lost; save it as a file, or press again.
failed-receipt = The server took it without a receipt number. Nothing is lost; save it as a file to be sure.
failed-refused = Not sent: the server does not take it. Nothing is lost; save it as a file.
failed-full = The server takes no more reports now. Nothing is lost; save it as a file, or press again later.
failed-busy = The server takes no reports now. It may have arrived. Nothing is lost; save it as a file, or press again later.
failed-large = Not sent: too large for the server. Nothing is lost; save it as a file, or switch a part off.
failed-start = Not sent: the system gave no thread for it. Nothing is lost; save it as a file, or press again.
failed-stopped = the thread that sent it stopped

## A report from outside.

outside-head = From outside: everything here was written by the sender. Read only.
outside-claims = It says it was made by { $app } { $version } ({ $commit }) on { $time }.
outside-empty = It has no parts.
copy = Copy
    .tooltip = Copies this part as text, as it is shown.
