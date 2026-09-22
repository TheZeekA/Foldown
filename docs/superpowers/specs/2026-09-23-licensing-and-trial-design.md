# Licensing and Trial Design

## Goal

Foldown becomes paid software. A new installation runs unrestricted for 14
days, after which the app opens to an activation screen and stays there until
a valid licence key is entered. Keys are perpetual, cover all future versions,
and are verified entirely offline. The application never contacts a network
service for licensing at any point in its lifetime.

## Commercial model

One payment grants a permanent licence to every current and future version.
Keys carry no expiry, no device limit, and no seat count. There is no
revocation mechanism and no activation server.

Keys embed a format version byte. Raising the minimum accepted version in a
future release invalidates every key issued before it, which is the only
remedy available if a key is leaked at scale. Real customers would be
re-issued keys through the fulfilment records.

## Licence state

`LicenseState` is one of `Trial { days_remaining }`, `Licensed { name, email }`,
or `Expired`. Clock tampering and unreadable trial markers both resolve to
`Expired`; they are not distinct user-facing states.

The trial is active while less than 14 whole days have elapsed since
`first_run`; it resolves to `Expired` from the start of the fifteenth day.
`days_remaining` is therefore 14 on first run and 1 on the final active day.

State is resolved once during `setup` and held in a `LicenseGate` managed by
Tauri. Activation recomputes it in place. A stored licence always wins over
trial state, so activating during an unexpired trial is permitted and
permanent.

## Key format

A key payload contains the format version, licensee name, licensee email, and
issue date, encoded as compact binary. The payload is signed with an Ed25519
private key and the payload-plus-signature is rendered as Crockford base32 in
hyphenated groups, prefixed `FOLD`.

Verification decodes the key, rejects unknown format versions, verifies the
signature against a public key compiled into the binary as a 32-byte constant,
and returns the licensee fields. Malformed input, a bad signature, a tampered
payload, and an unsupported version are all rejected with the same
user-facing message.

`ed25519-dalek` provides the primitives. The private key is never present in
this repository, in any build artifact, or in any committed configuration.

## Trial markers

Trial state is `{ first_run, last_seen }` written to three independent
locations, each of which survives uninstalling the application:

- Windows Credential Manager under a Foldown trial target, reusing the DPAPI
  wiring and serialization lock already in `native/credentials.rs`.
- A value under `HKCU\Software\Foldown`.
- A file under `%ProgramData%\Foldown`, outside `%APPDATA%`.

Values are obfuscated rather than stored as readable timestamps.

Resolution reads all three, takes the earliest `first_run` and the latest
`last_seen`, then rewrites all three so a deleted or corrupt marker heals from
the survivors. Absence of all three starts a new trial. A `last_seen` more than 24 hours
later than the current time indicates the system clock was wound back and
resolves to `Expired`. The tolerance absorbs timezone changes and routine
clock corrections without permitting a meaningful trial extension.

Markers sit behind one trait with three implementations. A failure in any
single backend is tolerated; failure of all three resolves to `Expired`.

## Enforcement

Enforcement lives in the Rust command layer, mirroring the existing
`ActiveWorkspace::require` pattern. `LicenseGate::require_active()` returns an
error unless the state is `Trial` or `Licensed`, and is called at the top of
every command that mutates a workspace or provides a paid capability:
`save_file`, `create_file`, `create_folder`, `move_path`, `delete_path`,
`duplicate_path`, `import_file`, both `import_image_asset` commands,
`restore_history_snapshot`, `convert_document`, `bulk_convert_documents`,
`export_webview_to_pdf`, and every command in `ai::commands`.

Read-only commands remain ungated so an expired installation can still reach
its own content.

The frontend lock screen is presentation only. Bypassing it yields a backend
that continues to refuse every gated command.

## Commands

`get_license_status` returns the current state and, when licensed, the
licensee name and email. `activate_license(key)` verifies a key, persists it,
recomputes state, and returns the new state or a rejection message.
`clear_license` removes a stored licence and is used for support and testing.

A stored licence is held in Windows Credential Manager alongside the trial
markers, not in `foldown.db`.

## UI

An activation screen replaces the entire application shell when state is
`Expired`. It provides a key entry field, a purchase link, and an **Open
workspace folder** action that reveals the most recent workspace in Explorer
through the existing opener plugin, so no one is locked away from their own
files. The action is hidden when no recent workspace is recorded.

During a trial, a countdown banner appears only in the final five days. The
Settings About page gains a licence panel showing the current state and
licensee details, and offering key entry during a trial.

A `license` zustand store matches the existing store conventions and is
initialized alongside settings in `App.tsx`.

## Fulfilment

A `tools/keygen` binary generates keys from a private key supplied by
environment variable or file path outside the repository. Sales run through
Stripe Payment Links with manual key generation and delivery at launch.
Automation, if added later, is a webhook endpoint holding the signing key as a
deployment secret; it remains entirely separate from the application, which
never calls it.

Stripe is not a merchant of record. VAT registration and remittance remain the
publisher's responsibility and are out of scope for this work.

## Distribution changes

`LICENSE.md` is replaced with a proprietary licence covering 1.5.0 and later.
The existing MIT text is preserved as `LICENSE-MIT-1.4.0.md`, since versions
already published under it remain MIT permanently. `package.json` sets
`private` to true and drops the `open-source` keyword. The README is rewritten
to describe paid software with a 14-day trial. Whether the public repository
is archived at the 1.4.0 tag or removed is a decision for the publisher and is
not part of this implementation.

## Verification

Rust unit tests cover key verification across valid keys, bad signatures,
tampered payloads, unsupported versions, and malformed input; trial arithmetic
at the day 0, day 13, day 14, and day 15 boundaries; earliest-wins resolution
across every partial combination of present markers; marker healing; and clock
rollback detection. Command-level tests assert that each gated command errors
when the gate is expired and succeeds when it is not.

Frontend tests cover activation screen rendering by state, key submission
success and rejection paths, and banner visibility thresholds.

Run `npm test`, `npm run build`, `cargo test`, and package the application.

## Out of scope

Device fingerprinting, seat limits, revocation lists, subscription or
maintenance expiry, online activation, and binary obfuscation. Each requires
infrastructure this design deliberately avoids.
