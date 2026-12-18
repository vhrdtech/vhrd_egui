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
