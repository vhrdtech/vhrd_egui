//! The functions that Typst calls, over its plugin protocol: arguments come in one buffer, the answer goes back as
//! bytes, and 1 says that the answer is an error. Nothing else is asked of the host.
#![expect(
    unsafe_code,
    reason = "the protocol passes pointers, and its functions are found by their names"
)]

use crate::PageError;

#[link(wasm_import_module = "typst_env")]
unsafe extern "C" {
    fn wasm_minimal_protocol_write_args_to_buffer(to: *mut u8);
    fn wasm_minimal_protocol_send_result_to_host(from: *const u8, len: usize);
}

/// The arguments of a call as texts, by their lengths in bytes.
fn arguments<const N: usize>(lengths: [usize; N]) -> Result<[String; N], String> {
    let mut all = vec![0; lengths.iter().sum()];
    // SAFETY: the host writes as many bytes as the lengths it called with come to, which is how long `all` is.
    unsafe { wasm_minimal_protocol_write_args_to_buffer(all.as_mut_ptr()) };
    let mut from = 0;
    let mut out = [const { String::new() }; N];
    for (out, length) in out.iter_mut().zip(lengths) {
        let part = all[from..from + length].to_vec();
        *out = String::from_utf8(part).map_err(|e| format!("no text: {e}"))?;
        from += length;
    }
    Ok(out)
}

/// Gives the answer to the host, and says whether it is one.
fn reply(answer: Result<Vec<u8>, String>) -> i32 {
    let (bytes, code) = match answer {
        Ok(bytes) => (bytes, 0),
        Err(e) => (e.into_bytes(), 1),
    };
    // SAFETY: `bytes` lives through the call, and the host copies it before the call ends.
    unsafe { wasm_minimal_protocol_send_result_to_host(bytes.as_ptr(), bytes.len()) };
    code
}

fn call<const N: usize>(
    lengths: [usize; N],
    of: impl FnOnce([String; N]) -> Result<Vec<u8>, PageError>,
) -> i32 {
    reply(arguments(lengths).and_then(|all| of(all).map_err(|e| e.to_string())))
}

// SAFETY: no other function of the module has this name.
#[unsafe(no_mangle)]
extern "C" fn letters(document: usize) -> i32 {
    call([document], |[document]| {
        Ok(crate::letters(&document).into_bytes())
    })
}

// SAFETY: no other function of the module has this name.
#[unsafe(no_mangle)]
extern "C" fn draw(document: usize, letters: usize, files: usize) -> i32 {
    call([document, letters, files], |[document, letters, files]| {
        crate::draw(&document, &letters, &files)
    })
}

// SAFETY: no other function of the module has this name.
#[unsafe(no_mangle)]
extern "C" fn answer(document: usize, files: usize) -> i32 {
    call([document, files], |[document, files]| {
        crate::answer(&document, &files)
    })
}

// SAFETY: no other function of the module has this name.
#[unsafe(no_mangle)]
extern "C" fn schema() -> i32 {
    call([], |[]| crate::schema())
}
