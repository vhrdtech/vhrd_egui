//! The texts a manifest carries for the app: held to their limits, signed with the rest, unknown to an older reader.

use ve_release::manifest::{
    ATTACHED_MAX, ATTACHMENTS_MAX, AttachError, Attached, Channel, MANIFEST_MAX, Manifest, Refused,
    check,
};

use crate::before;
use crate::support::{APP, TARGET, TestKeys, expect, sample, sign};

/// A manifest as [`sample`] makes it, with `text` attached as `a-list`.
fn with_text(text: &str) -> Manifest {
    let mut manifest = sample(Channel::Stable, 41, "0.28.0");
    manifest.attached.put("a-list", text).expect("attached");
    manifest
}

/// The JSON of a manifest whose `attached` is `attached`, written by hand.
fn json_with(attached: &str) -> String {
    let json = sample(Channel::Stable, 41, "0.28.0")
        .to_json()
        .expect("a manifest");
    json.replacen('{', &format!("{{ \"attached\": {attached},"), 1)
}

fn refusal(attached: &str) -> String {
    match Manifest::parse(json_with(attached).as_bytes()) {
        Err(Refused::Parse(e)) => e.to_string(),
        other => panic!("{attached:.80}: {other:?}"),
    }
}

/// `count` bytes of text.
fn text_of(count: u64) -> String {
    "a".repeat(usize::try_from(count).expect("a small count"))
}

#[test]
fn a_checked_manifest_hands_its_texts_on_word_for_word() {
    let keys = TestKeys::new();
    let text = "first line\n\"quoted\" \\ and ü\n";
    let json = with_text(text).to_json().expect("a manifest");
    let signature = sign(&keys.release, json.as_bytes());

    let verified = check(
        json.as_bytes(),
        &signature,
        &keys.keys(),
        &expect(Channel::Stable),
    )
    .expect("a good manifest");

    let attached = &verified.manifest().attached;
    assert_eq!(attached.get("a-list"), Some(text));
    assert_eq!(attached.get("another"), None);
    assert_eq!(attached.iter().collect::<Vec<_>>(), [("a-list", text)]);
}

#[test]
fn a_text_changed_after_signing_is_refused() {
    let keys = TestKeys::new();
    let json = with_text("good").to_json().expect("a manifest");
    let signature = sign(&keys.release, json.as_bytes());
    let forged = json.replace("good", "evil");

    let refused = check(
        forged.as_bytes(),
        &signature,
        &keys.keys(),
        &expect(Channel::Stable),
    );

    assert!(matches!(refused, Err(Refused::Signature(_))), "{refused:?}");
}

#[test]
fn a_manifest_without_texts_is_written_as_before() {
    let json = sample(Channel::Stable, 41, "0.28.0")
        .to_json()
        .expect("a manifest");
    assert!(!json.contains("attached"), "{json}");
}

/// An app out there with the reader of [`before`] still updates.
#[test]
fn a_reader_from_before_the_texts_accepts_a_manifest_with_them() {
    let keys = TestKeys::new();
    let manifest = with_text(&text_of(ATTACHED_MAX.0));
    let json = manifest.to_json().expect("a manifest");
    assert!(json.len() as u64 <= MANIFEST_MAX.0, "it fits the old limit");
    let signature = sign(&keys.release, json.as_bytes());
    let old_keys = before::Keys::new(&keys.release.pk.to_base64(), &keys.backup.pk.to_base64())
        .expect("two test keys");
    let old_expect = before::Expect {
        app: APP,
        channel: before::Channel::Stable,
        serial_seen: Some(40),
        target: TARGET,
        download_max: before::Bytes(1 << 20),
        now: std::time::UNIX_EPOCH,
    };

    let verified = before::check(json.as_bytes(), &signature, &old_keys, &old_expect)
        .expect("the older reader accepts it");

    assert_eq!(verified.manifest().serial, 41);
    assert_eq!(
        verified.manifest().version.to_string(),
        manifest.version.to_string()
    );
    assert_eq!(verified.target().url, manifest.targets[TARGET].url);
}

#[test]
fn texts_over_the_limit_are_refused_by_the_reader_and_the_writer() {
    let half = text_of(ATTACHED_MAX.0 / 2);
    let read = Manifest::parse(json_with(&format!(r#"{{"a":"{half}","b":"{half}"}}"#)).as_bytes())
        .expect("exactly the limit");
    assert_eq!(read.attached.get("b"), Some(half.as_str()));
    let why = refusal(&format!(r#"{{"a":"{half}","b":"{half}a"}}"#));
    assert!(why.contains("take more than"), "{why}");

    let mut attached = read.attached;
    assert_eq!(attached.put("c", "a"), Err(AttachError::TooLarge));
    assert_eq!(
        attached.put("b", &text_of(ATTACHED_MAX.0 / 2 + 1)),
        Err(AttachError::TooLarge)
    );
    assert_eq!(attached.get("b"), Some(half.as_str()), "it stays");
    assert_eq!(attached.put("b", "short"), Ok(()), "in place of the other");
    assert_eq!(attached.put("c", "a"), Ok(()), "now there is room");
}

#[test]
fn too_many_texts_and_bad_names_are_refused() {
    let entries = |count: usize| {
        let texts: Vec<String> = (0..count).map(|n| format!(r#""t{n}":"""#)).collect();
        format!("{{{}}}", texts.join(","))
    };
    Manifest::parse(json_with(&entries(ATTACHMENTS_MAX)).as_bytes()).expect("as many as fit");
    let why = refusal(&entries(ATTACHMENTS_MAX + 1));
    assert!(why.contains("more than 8 texts"), "{why}");
    for name in ["", "A", "a b", "a/b", "ä", &"a".repeat(65)] {
        let why = refusal(&format!(r#"{{"{name}":"x"}}"#));
        assert!(
            why.contains("the name of an attached text"),
            "{name}: {why}"
        );
        assert_eq!(
            Attached::default().put(name, "x"),
            Err(AttachError::Name),
            "{name}"
        );
    }
    let why = refusal(r#"{"a":"x","a":"y"}"#);
    assert!(why.contains("a is attached twice"), "{why}");
    for other in ["null", "[]", r#""x""#, r#"{"a":1}"#, r#"{"a":{}}"#] {
        refusal(other);
    }
}
