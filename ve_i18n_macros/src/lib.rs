//! ve_i18n's macros; use them through `ve_i18n` (`ve_i18n::locales!`, `ve_i18n::t!`), which documents them.
//!
//! Both read the calling crate's `locales/` directory under `CARGO_MANIFEST_DIR` while it compiles. They embed or
//! include every file they read with `include_str!`, so an edit to a file rebuilds the crate and checks it again.

use std::path::{Path, PathBuf};

use proc_macro::TokenStream;
use proc_macro2::Span;
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{Expr, Ident, LitStr, Token};

/// Declares the crate's domain: `pub(crate) static LOCALES`, every `locales/<lang>/*.ftl` embedded, and the test
/// that checks them. See `ve_i18n::locales!`.
#[proc_macro]
pub fn locales(input: TokenStream) -> TokenStream {
    if !input.is_empty() {
        return syn::Error::new(Span::call_site(), "locales!() takes no arguments")
            .to_compile_error()
            .into();
    }
    match locales_impl() {
        Ok(t) => t.into(),
        Err(e) => e.to_compile_error().into(),
    }
}

const NO_ENGLISH: &str = "no English source: add locales/en/<name>.ftl beside Cargo.toml";

fn locales_impl() -> syn::Result<proc_macro2::TokenStream> {
    let root = locales_dir()?;
    if ftl_files(&root.join("en"))?.is_empty() {
        return Err(call_site(NO_ENGLISH.to_owned()));
    }
    let mut sources = Vec::new();
    for lang in dir_entries(&root)?.into_iter().filter(|p| p.is_dir()) {
        let lang_name = file_name(&lang);
        for file in ftl_files(&lang)? {
            let file_name = file_name(&file);
            let path = path_str(&file)?;
            sources.push(quote! {
                ::ve_i18n::Source { lang: #lang_name, file: #file_name, text: ::core::include_str!(#path) }
            });
        }
    }
    Ok(quote! {
        /// The crate's translations, from `locales/<lang>/*.ftl` (ve_i18n).
        pub(crate) static LOCALES: ::ve_i18n::Domain =
            ::ve_i18n::Domain::new(::core::env!("CARGO_PKG_NAME"), &[#(#sources),*]);

        #[cfg(test)]
        #[test]
        fn ve_i18n_locales_check() {
            ::ve_i18n::check::assert_domain(&LOCALES, ::core::env!("CARGO_MANIFEST_DIR"));
        }
    })
}

/// Looks up a message of the calling crate in the language in use, checked against English while compiling. See
/// `ve_i18n::t!`.
#[proc_macro]
pub fn t(input: TokenStream) -> TokenStream {
    let call = syn::parse_macro_input!(input as Call);
    match t_impl(&call) {
        Ok(t) => t.into(),
        Err(e) => e.to_compile_error().into(),
    }
}

struct Call {
    lang: Option<Expr>,
    id: LitStr,
    args: Vec<(Ident, Expr)>,
}

impl Parse for Call {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let lang = if input.peek(Token![in]) {
            input.parse::<Token![in]>()?;
            let e: Expr = input.parse()?;
            input.parse::<Token![,]>()?;
            Some(e)
        } else {
            None
        };
        let id: LitStr = input.parse()?;
        let mut args = Vec::new();
        while input.parse::<Option<Token![,]>>()?.is_some() && !input.is_empty() {
            let name: Ident = input.parse()?;
            input.parse::<Token![=]>()?;
            args.push((name, input.parse()?));
        }
        if !input.is_empty() {
            return Err(input.error("expected `, name = value`"));
        }
        Ok(Self { lang, id, args })
    }
}

fn t_impl(call: &Call) -> syn::Result<proc_macro2::TokenStream> {
    let full = call.id.value();
    let (id, attribute) = match full.split_once('.') {
        Some((id, a)) => (id.to_owned(), Some(a.to_owned())),
        None => (full.clone(), None),
    };
    let en = locales_dir()?.join("en");
    let files = ftl_files(&en)?;
    if files.is_empty() {
        return Err(syn::Error::new(call.id.span(), NO_ENGLISH));
    }
    let mut catalog = ve_i18n_ftl::Catalog::default();
    let mut includes = Vec::new();
    for file in &files {
        let text = std::fs::read_to_string(file)
            .map_err(|e| call_site(format!("locales/en/{}: {e}", file_name(file))))?;
        let source = ve_i18n_ftl::parse(&text);
        if let Some(p) = source.problems.first() {
            return Err(syn::Error::new(
                call.id.span(),
                format!("locales/en/{}:{}: {}", file_name(file), p.line, p.what),
            ));
        }
        if let Some(clash) = catalog.extend(source.catalog).first() {
            return Err(syn::Error::new(
                call.id.span(),
                format!(
                    "locales/en/{}: `{clash}` is defined in another English file too",
                    file_name(file)
                ),
            ));
        }
        let path = path_str(file)?;
        includes.push(quote! { const _: &str = ::core::include_str!(#path); });
    }
    let given: Vec<String> = call.args.iter().map(|(n, _)| n.to_string()).collect();
    if let Err(fault) = check_call(&catalog, &id, attribute.as_deref(), &given) {
        let span = fault
            .arg
            .and_then(|i| call.args.get(i))
            .map_or_else(|| call.id.span(), |(name, _)| name.span());
        return Err(syn::Error::new(
            span,
            format!("{} (locales/en/*.ftl)", fault.what),
        ));
    }
    let attr = match &attribute {
        Some(a) => quote! { ::core::option::Option::Some(#a) },
        None => quote! { ::core::option::Option::None },
    };
    let args = call.args.iter().map(|(name, value)| {
        let key = name.to_string();
        quote! { (#key, ::ve_i18n::ToArg::to_arg(&(#value))) }
    });
    let lookup = match &call.lang {
        Some(lang) => quote! { crate::LOCALES.format_in(#lang, #id, #attr, [#(#args),*]) },
        None => quote! { crate::LOCALES.format(#id, #attr, [#(#args),*]) },
    };
    Ok(quote! {{
        #(#includes)*
        #lookup
    }})
}

/// Why a `t!` call does not fit English: on the id, or on the argument at `arg`.
#[derive(Debug, PartialEq, Eq)]
struct Fault {
    arg: Option<usize>,
    what: String,
}

/// Checks a call of message `id` (its `attribute`) with the variables `given` against the English `catalog`.
fn check_call(
    catalog: &ve_i18n_ftl::Catalog,
    id: &str,
    attribute: Option<&str>,
    given: &[String],
) -> Result<(), Fault> {
    let on_id = |what: String| Fault { arg: None, what };
    let shown = attribute.map_or(String::new(), |a| format!(".{a}"));
    let Some(entry) = catalog.messages.get(id) else {
        return Err(on_id(format!("no message `{id}` in English")));
    };
    if entry.part(attribute).is_none() {
        let what = if attribute.is_some() {
            "no attribute"
        } else {
            "no value, only attributes,"
        };
        return Err(on_id(format!("`{id}` has {what} `{id}{shown}` in English")));
    }
    let wanted = catalog.variables(id, attribute).unwrap_or_default();
    if let Some(i) = given.iter().position(|g| !wanted.contains(g)) {
        return Err(Fault {
            arg: Some(i),
            what: format!(
                "`{id}{shown}` does not use `${}`; it uses {}",
                given[i],
                list(&wanted)
            ),
        });
    }
    let missing: Vec<String> = wanted
        .iter()
        .filter(|w| !given.contains(w))
        .map(|m| format!("{m} = ..."))
        .collect();
    if !missing.is_empty() {
        return Err(on_id(format!("`{id}{shown}` needs {}", missing.join(", "))));
    }
    Ok(())
}

fn list(names: &std::collections::BTreeSet<String>) -> String {
    if names.is_empty() {
        return "no variables".to_owned();
    }
    names
        .iter()
        .map(|n| format!("${n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn locales_dir() -> syn::Result<PathBuf> {
    let dir = std::env::var_os("CARGO_MANIFEST_DIR")
        .ok_or_else(|| call_site("CARGO_MANIFEST_DIR is not set: build with cargo".to_owned()))?;
    Ok(PathBuf::from(dir).join("locales"))
}

fn dir_entries(dir: &Path) -> syn::Result<Vec<PathBuf>> {
    let read = std::fs::read_dir(dir).map_err(|e| call_site(format!("{}: {e}", dir.display())))?;
    let mut out = Vec::new();
    for entry in read {
        out.push(
            entry
                .map_err(|e| call_site(format!("{}: {e}", dir.display())))?
                .path(),
        );
    }
    out.sort();
    Ok(out)
}

fn ftl_files(dir: &Path) -> syn::Result<Vec<PathBuf>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    Ok(dir_entries(dir)?
        .into_iter()
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "ftl"))
        .collect())
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn path_str(p: &Path) -> syn::Result<String> {
    p.to_str()
        .map(str::to_owned)
        .ok_or_else(|| call_site(format!("{} is not UTF-8", p.display())))
}

fn call_site(msg: String) -> syn::Error {
    syn::Error::new(Span::call_site(), msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EN: &str = "\
hidden-n = { $n ->
    [one] { $n } more item
   *[other] { $n } more items
}
    .tooltip = Show { $n } in { -app-name }
quit = Quit?
only-attrs =
    .title = Title
with-ref = { hidden-n } of { $total }
";

    fn check(full: &str, given: &[&str]) -> Result<(), Fault> {
        let catalog = ve_i18n_ftl::parse(EN).catalog;
        let (id, attribute) = match full.split_once('.') {
            Some((id, a)) => (id, Some(a)),
            None => (full, None),
        };
        let given: Vec<String> = given.iter().map(|g| (*g).to_owned()).collect();
        check_call(&catalog, id, attribute, &given)
    }

    fn on_id(what: &str) -> Result<(), Fault> {
        Err(Fault {
            arg: None,
            what: what.to_owned(),
        })
    }

    #[test]
    fn a_call_that_fits_passes() {
        assert_eq!(check("quit", &[]), Ok(()));
        assert_eq!(check("hidden-n", &["n"]), Ok(()));
        assert_eq!(check("hidden-n.tooltip", &["n"]), Ok(()));
        assert_eq!(check("only-attrs.title", &[]), Ok(()));
        assert_eq!(check("with-ref", &["total", "n"]), Ok(()));
    }

    #[test]
    fn a_missing_message_or_part_is_refused() {
        assert_eq!(check("gone", &[]), on_id("no message `gone` in English"));
        assert_eq!(
            check("quit.tooltip", &[]),
            on_id("`quit` has no attribute `quit.tooltip` in English")
        );
        assert_eq!(
            check("only-attrs", &[]),
            on_id("`only-attrs` has no value, only attributes, `only-attrs` in English")
        );
    }

    #[test]
    fn variables_must_match_both_ways() {
        assert_eq!(
            check("quit", &["n"]),
            Err(Fault {
                arg: Some(0),
                what: "`quit` does not use `$n`; it uses no variables".to_owned()
            })
        );
        assert_eq!(check("hidden-n", &[]), on_id("`hidden-n` needs n = ..."));
        assert_eq!(
            check("with-ref", &["total"]),
            on_id("`with-ref` needs n = ...")
        );
        assert_eq!(
            check("hidden-n", &["n", "total"]),
            Err(Fault {
                arg: Some(1),
                what: "`hidden-n` does not use `$total`; it uses $n".to_owned()
            })
        );
    }
}
