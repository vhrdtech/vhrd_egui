//! What `ve-release sign` asks the person: a frame with what is signed and its hash, then a password or a yes.

use vc_prompt::{Frame, Person, PromptError, Zeroizing, confirm};
use ve_release::manifest::{Sha256Digest, Signer};

use super::secret::{Key, Opened, SecretError, TrustedKeys};

/// What is signed or published, as a frame shows it.
pub(crate) struct Facts<'a> {
    pub(crate) app: &'a str,
    pub(crate) tag: &'a str,
    pub(crate) repo: &'a str,
    pub(crate) channel: &'a str,
    /// The manifest's file name.
    pub(crate) file: &'a str,
    pub(crate) serial: u64,
    pub(crate) sha256: Sha256Digest,
    /// The host of the site that moves with the release.
    pub(crate) site: Option<&'a str>,
    /// The names of the texts put into the published manifest, where that is all the run does.
    pub(crate) texts: Option<String>,
}

impl Facts<'_> {
    fn on(&self, frame: Frame) -> Frame {
        let frame = frame
            .field("App", self.app)
            .field("Release", self.tag)
            .field("Repository", self.repo)
            .field("Channel", self.channel)
            .field("File", self.file)
            .field("SHA-256", self.sha256.to_string())
            .field("Serial", self.serial.to_string());
        let frame = match &self.texts {
            Some(texts) => frame.field("Texts", texts.as_str()),
            None => frame,
        };
        match self.site {
            Some(site) => frame.field("Site", site),
            None => frame,
        }
    }
}

/// The key, opened with the passwords the person types where it is not open yet.
pub(crate) fn open_key(
    key: Key,
    keys: &TrustedKeys,
    facts: &Facts<'_>,
    person: &mut dyn Person,
) -> Result<Opened, SecretError> {
    let signs = match &facts.texts {
        None => format!(
            "The draft is checked. The key signs {}, which names every package and its hash.",
            facts.file
        ),
        Some(_) => format!(
            "The published manifest is checked. The key signs {} anew: the same release, with the texts below for the app.",
            facts.file
        ),
    };
    let slow = "The key has a password of its own. Opening it takes a moment, on purpose.";
    let title = "Your turn: the password of the signing key";
    let (text, frame) = match key {
        Key::Opened(opened) => return Ok(*opened),
        Key::Sealed { text, from } => {
            let frame = Frame::new(title).text(signs).text(slow);
            (text, facts.on(frame).field("Key", from))
        }
        Key::Attached { attachment, entry } => {
            let frame = Frame::new("Your turn: the password of the KeePassXC database")
                .text(signs)
                .text("The key is attached to an entry of this database.");
            let database = attachment.database().display().to_string();
            person.show(
                &facts
                    .on(frame)
                    .field("Database", database)
                    .field("Entry", entry.as_str()),
            );
            let text = attachment
                .ask(person, "Database password")
                .map_err(SecretError::Key)?;
            let frame = Frame::new(title)
                .text(slow)
                .field("Release", facts.tag)
                .field("Key", entry);
            (text, frame)
        }
    };
    person.show(&frame);
    let secret = text
        .ask_open(person, "Key password")
        .map_err(SecretError::Key)?;
    keys.trust(secret)
}

/// Whether to publish the draft, signed by `signer`. No by default.
pub(crate) fn publish(
    facts: &Facts<'_>,
    signer: Signer,
    person: &mut dyn Person,
) -> Result<bool, PromptError> {
    let frame = Frame::new(format!("Your turn: publish {}?", facts.tag))
        .text(format!(
            "The manifest is signed with {signer}. A yes uploads it, publishes the release and offers it to every \
             user of the {} channel.",
            facts.channel
        ))
        .text("Only y or yes publishes. Any other answer leaves the draft as it is.");
    person.show(&facts.on(with_site(frame, facts)));
    confirm(person, &format!("Publish {}?", facts.tag))
}

/// Whether to put the manifest with other texts, signed by `signer`, in place of the published one. No by default.
pub(crate) fn replace_texts(
    facts: &Facts<'_>,
    signer: Signer,
    person: &mut dyn Person,
) -> Result<bool, PromptError> {
    let title = format!("Your turn: replace {}?", facts.file);
    let frame = Frame::new(title)
        .text(format!(
            "It is signed with {signer}. A yes gives the texts to every user of the {} channel; the release stays the same.",
            facts.channel
        ))
        .text("Only y or yes replaces it. Any other answer leaves the channel as it is.");
    person.show(&facts.on(frame));
    confirm(person, &format!("Replace {}?", facts.file))
}

/// `frame` with what follows for the site, where one moves with the release.
fn with_site(frame: Frame, facts: &Facts<'_>) -> Frame {
    match facts.site {
        Some(site) => frame.text(format!(
            "The web build then goes to {site}, for everyone who opens it or a device's page. An address there that this \
             version does not have stays as it is."
        )),
        None => frame,
    }
}

/// Whether to move the channel to a release that is published already. No by default.
pub(crate) fn move_channel(
    facts: &Facts<'_>,
    person: &mut dyn Person,
) -> Result<bool, PromptError> {
    let title = format!(
        "Your turn: move the {} channel to {}?",
        facts.channel, facts.tag
    );
    let frame = Frame::new(title)
        .text(format!(
            "{} is signed and published already. A yes offers it to every user of the {} channel.",
            facts.tag, facts.channel
        ))
        .text("Only y or yes moves the channel. Any other answer leaves it as it is.");
    person.show(&facts.on(with_site(frame, facts)));
    let question = format!("Move the {} channel to {}?", facts.channel, facts.tag);
    confirm(person, &question)
}

/// In place of the person in a run that has nothing to ask: a question is an error, never an answer.
pub(crate) struct Nobody;

impl Person for Nobody {
    fn show(&mut self, _frame: &Frame) {}

    fn say(&mut self, _line: &str) {}

    fn password(&mut self, _prompt: &str) -> Result<Zeroizing<String>, PromptError> {
        Err(PromptError::NoTerminal)
    }

    fn answer(&mut self, _question: &str) -> Result<String, PromptError> {
        Err(PromptError::NoTerminal)
    }
}
