# Contributing

This project is a foundation for others to build on, for the benefit of everybody who films. You do not have to be a programmer.

**Please know:** its author does not develop it further. Reports and pull requests are welcome, but they may wait for a long time or stay without an answer. If you need something soon, fork the repository. You need no permission for that.

## The most useful things

1. **Camera reports.** Tell us what works on your model and platform, with the form [Camera report](../../issues/new/choose).
2. **Platforms.** Linux, Windows, Android, iPhone and iPad have never seen a real camera yet.
3. **Instructions.** Where did you get stuck?
4. **Translations.** The [recipe](docs/EXTENDING.md#add-a-language) needs four small steps.
5. **Code.** Start with the [first tasks](docs/GOOD_FIRST_ISSUES.md).

The language of the project is English. Simple English is good English here.

## Your first change

1. For anything bigger than a small fix, open an issue first. It saves you from working in vain.
2. Fork the repository, create a branch, follow [BUILDING.md](docs/BUILDING.md). The quick start needs only Rust.
3. Read [ARCHITECTURE.md](docs/ARCHITECTURE.md), and [PROTOCOL.md](docs/PROTOCOL.md) if your change touches cameras. [EXTENDING.md](docs/EXTENDING.md) has recipes.
4. Run the checks:

   ```
   cargo fmt --all
   cargo clippy -p dela-core --all-targets --locked -- -D warnings
   cargo test -p dela-core --release --locked
   node tools/check-lang.mjs
   node tools/check-docs.mjs
   ```
5. Add a line under *Unreleased* in `CHANGELOG.md` and your name to `AUTHORS.md` if you like.
6. Commit with `git commit -s` (see [below](#license-and-origin-of-your-work)) and open a pull request.

## Protect the cameras

A wrong command can freeze a Lumix until the battery is pulled, or end a running recording. Therefore:

- Every request goes through `core/src/safety.rs`. No second way to the camera.
- New commands and changed rules need a measurement on a real camera, [in this form](docs/PROTOCOL.md#changing-a-rule-or-adding-a-command).
- Never send firmware, format, delete or power commands. Such changes are not accepted.
- Try things on your own camera with an empty card, never on a job.

## How we write code

- Small changes with a single topic.
- Comments explain why, not what. Every public item in Rust has a documentation comment, the compiler insists.
- New texts are English in the code (`tr!("…")` or `t('…')`) with a translation in `ui/lang`. If you do not speak a language, say so in the pull request and somebody will help.
- Error messages say what happened and what to do next.
- A camera that behaves differently gets into the simulator first, then into a test, then into the code.
- No new dependency without a reason, and only with a license compatible with the GPL 3. Nothing may be loaded from the internet at runtime. No telemetry.
- Every source file starts with the two lines `SPDX-License-Identifier` and `Copyright`.
- AI tools are allowed. You are responsible for what you hand in: understand it, test it, and never present an assumption about a camera as a measurement.

## License and origin of your work

You keep the copyright to your work. By contributing you agree that it is published under the same terms as the project: the GPL, version 3 or later, with the additional terms and the additional permission in [NOTICE](NOTICE). There is no contract to sign.

We only ask you to confirm that you are allowed to contribute the work, by the [Developer Certificate of Origin](https://developercertificate.org). `git commit -s` adds the line for it:

```
Signed-off-by: Your Name <you@example.com>
```

Forgotten? `git commit --amend -s`, or `git rebase --signoff main` for several commits.

No code or documents from Panasonic's programs, SDK or firmware, and nothing from projects whose license does not fit. Always name your sources.

## Who looks after this

Felix Klein ([dela-media](https://dela-media.com)) created the project and shares it as it is. **Maintainers are wanted:** if you want to review, merge and release, open an issue that says what you have in mind, or simply start with good pull requests. The safety rules for cameras stay, whoever is in charge.

You carry on in a fork? Give it a name of its own, keep [NOTICE](NOTICE), and tell us in an issue, so that others find it.

## Behaviour

Be friendly and factual, see the [Code of Conduct](CODE_OF_CONDUCT.md).
