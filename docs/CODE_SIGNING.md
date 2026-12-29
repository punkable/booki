# Code signing policy

**Today:** Booki's installers do not have a Windows certificate yet, so SmartScreen may warn the first time. Every update is signed with Booki's own key, and Booki installs none without that signature.

**What comes next:** Booki is asking [SignPath Foundation](https://signpath.org/) for the certificate it gives to open source projects. If it is accepted, this page will say so, and the publisher that Windows shows will be SignPath Foundation.

## How a release is made

- Only from the source in this repository, on machines of GitHub, by [release.yml](../.github/workflows/release.yml), which anybody can read.
- Only from what is on `main`, and after all the checks pass.
- Only Booki's own files are signed: the program, its uninstaller and the installers. Third-party tools remain separate. For Booki’s own optional Pulso and Estudio add-ons, a separate workflow signs update manifests that bind the exact executable, version, protocol and architecture. This signature is for Booki’s verifier and does not provide a Windows publisher certificate.
- Each release is approved by hand by an approver.

## Who does what

- Committers and reviewers: [punkable](https://github.com/punkable)
- Approvers: [punkable](https://github.com/punkable)

What others propose is reviewed by a committer before it goes in. Part of the code is written with the help of an AI assistant, and the history says which: the maintainer answers for it as for the rest.

## Privacy

What stays on the PC, what goes out and when is in [Privacy and your data](PRIVACY.md). There is no telemetry and no account. By itself Booki only looks for updates and fetches the icon of a website you pin; anything else is something you turn on.

## Something wrong?

If a file says it is Booki and you do not trust it, write as [SECURITY.md](../SECURITY.md) says.
