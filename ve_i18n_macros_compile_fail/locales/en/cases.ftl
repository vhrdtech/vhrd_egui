# The English the cases are checked against.
quit = Quit { -app-name }?
hidden-n = { $n ->
    [one] { $n } more item
   *[other] { $n } more items
}
    .tooltip = Show the { $n } hidden
