# Governance

This document describes how the Termite project is run: who makes decisions,
how they are made and how to take on more responsibility. It will grow with
the project; changes to it go through a pull request like any other change.

## Roles

**Users** build applications with Termite in any of its languages. Questions,
bug reports, feature ideas and links to what you built (see the
[showcase](docs/showcase.md)) all help.

**Contributors** are anyone who has had an issue, a review, documentation or
code accepted. Contributors follow the [contributing guide](CONTRIBUTING.md)
and the [code of conduct](CODE_OF_CONDUCT.md). No sign-up is needed.

**Maintainers** have write access to the repository. They:

- review and merge pull requests, and keep `main` green;
- triage issues and discussions, and label suitable ones as
  "good first issue";
- review and accept OpenSpec change proposals;
- cut releases under the [stability policy](docs/stability.md), including
  patch releases from the `release/X.Y` maintenance branches;
- handle security reports under the [security policy](SECURITY.md) and code
  of conduct reports under the [code of conduct](CODE_OF_CONDUCT.md).

**The project lead** is the repository owner. The lead holds the publishing
credentials (crates.io, PyPI Trusted Publishing and the release
environment), manages repository settings, appoints maintainers and makes the
final call when maintainers cannot reach agreement.

The current maintainers are the people with write access to
[vanedaltro/termite](https://github.com/vanedaltro/termite); today that is
the project lead.

## How decisions are made

Most decisions happen in pull requests: a change that passes CI and has a
maintainer's approval is merged.

Changes to behavior that users can see go through
[OpenSpec](https://github.com/Fission-AI/OpenSpec) in [`openspec/`](openspec):

1. **Discuss** the idea in an issue or a GitHub Discussion first when it is
   large or its direction is unclear, so effort is not wasted.
2. **Propose.** Open a pull request that adds a change under
   `openspec/changes/<name>/` with a proposal (why and what), spec deltas
   (the requirements and scenarios), a design when there are real choices to
   explain, and tasks. `openspec validate --all --strict` must pass.
3. **Review.** Maintainers and anyone interested comment on the proposal.
   Acceptance means a maintainer approves and merges it; it is then the
   agreed scope for the implementation.
4. **Implement** against the tasks, in the same pull request or later ones.
5. **Archive.** Once delivered and verified, the change is archived into
   `openspec/changes/archive/` and its deltas become part of the baseline
   specs in `openspec/specs/`.

Bug fixes, documentation, tests and internal refactoring that do not change
specified behavior do not need a proposal.

Decisions that affect compatibility (anything in the
[stability policy](docs/stability.md): a breaking change, an MSRV bump,
dropping a platform, a new C ABI major version) need an OpenSpec proposal
and the project lead's approval, and are recorded in the changelog.

The direction of the project is kept in the [roadmap](openspec/roadmap.md).
Anyone can propose changes to it through a pull request.

Maintainers aim for consensus. When it cannot be reached after discussion,
the project lead decides and records the reasoning in the pull request or
proposal.

## Becoming a contributor

Pick an issue labelled "good first issue" or "help wanted", or anything that
interests you, and say in the issue that you are working on it. Read
[CONTRIBUTING.md](CONTRIBUTING.md), run `just verify` before you open a pull
request and fill in the pull request checklist. Contributions are licensed
under MIT OR Apache-2.0, as stated in CONTRIBUTING.md.

## Becoming a maintainer

Contributors who have, over several months, made sustained, high-quality
contributions (code, reviews, triage or documentation), shown good judgement
about compatibility and followed the code of conduct can be invited to become
maintainers. Any maintainer can nominate a contributor, and contributors may
ask to be considered. The project lead decides, after the existing
maintainers have had a chance to comment.

New maintainers start with triage and review permissions and get merge rights
once they are familiar with the release and verification process. Publishing
credentials stay with the project lead unless the lead delegates them.

A maintainer who is inactive for six months, or who asks to step down,
becomes an emeritus maintainer and their write access is removed; they can
return by asking. A maintainer who seriously or repeatedly breaks the code of
conduct can be removed by the project lead.

## Changes to this document

Changes to this governance document are made by pull request and need the
project lead's approval.
