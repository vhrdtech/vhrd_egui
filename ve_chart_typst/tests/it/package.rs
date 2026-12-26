//! The package as a page uses it: its wasm is built, and the `typst` command compiles pages with it. Where one of
//! them is missing the test says so.
#![expect(
    clippy::disallowed_methods,
    reason = "a test on the desk builds the plugin and runs typst; it never runs in a browser"
)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use serde_json::Value;
use ve_chart_doc::kinds;

const TARGET: &str = "wasm32-unknown-unknown";
const CRATE: &str = env!("CARGO_MANIFEST_DIR");

/// A command that knows nothing of the cargo that runs this test.
fn command(program: &str) -> Command {
    let mut command = Command::new(program);
    for (name, _) in std::env::vars_os() {
        let is_ours = name.to_str().is_some_and(|n| {
            n.starts_with("CARGO_PKG") || n.starts_with("CARGO_MANIFEST") || n == "RUSTFLAGS"
        });
        if is_ours {
            command.env_remove(name);
        }
    }
    command
}

/// The plugin, built; else what is missing for that.
fn plugin() -> Result<PathBuf, &'static str> {
    let sysroot = command("rustc").args(["--print", "sysroot"]).output();
    let sysroot = sysroot.map_err(|_| "rustc")?.stdout;
    let sysroot = PathBuf::from(String::from_utf8(sysroot).unwrap().trim());
    if !sysroot.join("lib/rustlib").join(TARGET).exists() {
        return Err("the target wasm32-unknown-unknown");
    }
    let built = command(env!("CARGO"))
        .current_dir(CRATE)
        .args(["build", "--lib", "--profile", "plugin", "--target", TARGET])
        .arg("--message-format=json-render-diagnostics")
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&built.stderr);
    assert!(built.status.success(), "{errors}");
    let lines = String::from_utf8(built.stdout).unwrap();
    let file = lines
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|m| m["target"]["name"] == "ve_chart_typst")
        .flat_map(|m| m["filenames"].as_array().cloned().unwrap_or_default())
        .find_map(|f| {
            f.as_str()
                .filter(|f| f.ends_with(".wasm"))
                .map(PathBuf::from)
        });
    Ok(file.expect("cargo names the wasm that it built"))
}

/// A folder with the package and its examples, the plugin in it, once per run of the tests.
fn folder() -> Result<&'static Path, &'static str> {
    static FOLDER: OnceLock<Result<PathBuf, &'static str>> = OnceLock::new();
    let folder = FOLDER.get_or_init(|| {
        if command("typst").arg("--version").output().is_err() {
            return Err("typst");
        }
        let plugin = plugin()?;
        // nextest runs each test in a process of its own
        let to = Path::new(env!("CARGO_TARGET_TMPDIR")).join(std::process::id().to_string());
        for part in ["package", "examples"] {
            std::fs::create_dir_all(to.join(part)).unwrap();
            for file in std::fs::read_dir(Path::new(CRATE).join(part)).unwrap() {
                let file = file.unwrap();
                std::fs::copy(file.path(), to.join(part).join(file.file_name())).unwrap();
            }
        }
        std::fs::copy(plugin, to.join("package/charts.wasm")).unwrap();
        Ok(to)
    });
    folder.as_deref().map_err(|e| *e)
}

macro_rules! need {
    () => {
        match folder() {
            Ok(folder) => folder,
            Err(what) => {
                println!("skipped: {what} missing");
                return;
            }
        }
    };
}

/// Runs typst on a page of the folder, without the fonts of this machine.
fn typst(folder: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let done = command("typst")
        .current_dir(folder)
        .arg(args[0])
        .args(["--root", ".", "--ignore-system-fonts"])
        .args(&args[1..])
        .output()
        .unwrap();
    if done.status.success() {
        Ok(done.stdout)
    } else {
        Err(String::from_utf8_lossy(&done.stderr).into_owned())
    }
}

/// The values of the `metadata` labelled `<it>` on a page.
fn metadata(folder: &Path, name: &str, page: &str) -> Vec<Value> {
    std::fs::write(folder.join(name), page).unwrap();
    let found = typst(folder, &["query", name, "<it>", "--field", "value"]);
    serde_json::from_slice(&found.unwrap_or_else(|e| panic!("{e}"))).unwrap()
}

#[test]
fn a_page_with_four_charts_compiles_to_one_page() {
    let folder = need!();
    typst(folder, &["compile", "examples/page.typ", "page-{p}.svg"])
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(!folder.join("page-2.svg").exists(), "it is one page");
    let page = std::fs::read_to_string(folder.join("page-1.svg")).unwrap();
    assert_eq!(page.matches("<image").count(), 4);
}

#[test]
fn the_plugin_draws_the_same_bytes_as_the_crate() {
    let folder = need!();
    let mut page = String::from("#let plug = plugin(\"package/charts.wasm\")\n");
    for kind in kinds() {
        std::fs::write(folder.join(format!("{}.json", kind.name)), kind.example).unwrap();
        page += &format!(
            "#let doc = read(\"{}.json\", encoding: none)\n\
             #metadata((str(plug.letters(doc)), str(plug.draw(doc, bytes(\"{{}}\"), bytes(\"{{}}\"))), \
             str(plug.answer(doc, bytes(\"{{}}\"))))) <it>\n",
            kind.name
        );
    }
    let found = metadata(folder, "same.typ", &page);
    assert_eq!(found.len(), kinds().len());
    for (kind, found) in kinds().iter().zip(found) {
        let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap();
        let own = [
            ve_chart_typst::letters(kind.example),
            text(ve_chart_typst::draw(kind.example, "{}", "{}").unwrap()),
            text(ve_chart_typst::answer(kind.example, "{}").unwrap()),
        ];
        for (i, own) in own.iter().enumerate() {
            assert!(found[i] == **own, "{}: answer {i} differs", kind.name);
        }
    }
}

#[test]
fn every_kind_is_a_function_and_draws_its_example() {
    let folder = need!();
    let names = kinds().iter().map(|k| k.name.replace('_', "-"));
    let own = names.collect::<Vec<_>>();
    let page = "#import \"package/lib.typ\" as charts\n\
        #metadata(charts.schema().kinds.map(k => k.name)) <it>\n\
        #for kind in charts.schema().kinds {\n\
          let draw = dictionary(charts).at(kind.name.replace(\"_\", \"-\"))\n\
          let example = kind.example\n\
          let known = (\"chart\", \"kind\", \"title\", \"source\", \"data\", \"axes\", \"input\", \"look\")\n\
          for name in example.keys() { assert(name in known, message: name) }\n\
          let data = if \"data\" in example {\n\
            let data = example.data\n\
            if \"rows\" in data { (data.rows,) } else if \"text\" in data { (data.text,) } else { (data.columns,) }\n\
          } else { () }\n\
          let more = (:)\n\
          for name in (\"title\", \"source\", \"axes\", \"input\") {\n\
            if name in example { more.insert(name, example.at(name)) }\n\
          }\n\
          draw(..data, ..more, width: 90%, theme: \"dark\", size: 7pt)\n\
        }\n";
    let found = metadata(folder, "kinds.typ", page);
    let found = found[0].as_array().unwrap().iter();
    let found = found.map(|n| n.as_str().unwrap().replace('_', "-"));
    assert_eq!(found.collect::<Vec<_>>(), own);
    let drawn = typst(folder, &["compile", "kinds.typ", "kinds.pdf"]);
    drawn.unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn a_page_says_which_field_is_wrong() {
    let folder = need!();
    let page = "#import \"package/lib.typ\" as charts\n#charts.fit(x: (1, 2), y: (1, 2), modell: \"line\")\n";
    std::fs::write(folder.join("wrong.typ"), page).unwrap();
    let error = typst(folder, &["compile", "wrong.typ", "wrong.pdf"]).unwrap_err();
    assert!(error.contains("input: `modell` is not known"), "{error}");
}

#[test]
fn a_chart_is_as_wide_as_its_place_and_in_the_size_of_the_page() {
    let folder = need!();
    let page = "#import \"package/lib.typ\" as charts\n\
        #set page(width: 180mm, margin: 10mm, height: auto)\n\
        #set text(size: 10pt)\n\
        #let fit = charts.chart-document(\"fit\", x: (1, 2, 3, 4), y: (2, 4, 6, 8.1))\n\
        #let sized(body) = context { let s = measure(body, width: 160mm); [#metadata((s.width.mm(), s.height.mm())) <it>] }\n\
        #sized(charts.chart(fit))\n\
        #sized(charts.chart(fit, width: 50%, notes: false))\n\
        #sized(charts.chart(fit + (look: (width: \"70 mm\", notes: false))))\n\
        #sized(charts.chart(fit, width: 75mm, height: 60mm, notes: false))\n";
    let found = metadata(folder, "sizes.typ", page);
    let sides = |v: &Value| [0, 1].map(|i| v[i].as_f64().unwrap());
    let widths = found.iter().map(|v| (sides(v)[0] * 100.0).round() / 100.0);
    assert_eq!(widths.collect::<Vec<_>>(), [160.0, 80.0, 70.0, 75.0]);
    assert!((sides(&found[3])[1] - 60.0).abs() < 0.01, "{found:?}");
}
