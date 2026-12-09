## Summary

<!-- What does this change do, and why? Link the issue it closes (Closes #123). -->

## OpenSpec

<!-- For a change in user-visible behavior, link the change under openspec/changes/
     (or say it is a bug fix, documentation, test or refactoring that needs none). -->

## Checklist

See [CONTRIBUTING.md](../CONTRIBUTING.md) for details.

- [ ] `just verify` passes locally (formatting, Rust tests, native fixture replay, specs, README snippets, version check).
- [ ] If this touches the scene protocol, the C ABI or a binding: `just consumers` passes (the six-language suite).
- [ ] Shared behavior goes through the scene protocol, with a replay fixture under `tests/fixtures/` registered in `tests/verify_workspace.py`.
- [ ] Existing output stays identical: new options are opt-in and every existing fixture replays with unchanged replies.
- [ ] The C ABI stays additive: a new protocol feature bumps the ABI minor (`termite_abi_version` and the minimum in `tests/verify_capabilities.py`) and is documented with that version in `docs/dashboard-protocol.md`.
- [ ] Nothing in the [stability policy](../docs/stability.md) is broken, or the break is intended and listed in `CHANGELOG.md`.
- [ ] Docs track the change: `docs/support-matrix.md`, the relevant protocol or guide page, and a `CHANGELOG.md` entry under `[Unreleased]`.
- [ ] README snippets still match their source files (`just snippets`).
- [ ] New tests wait for conditions, not fixed times, and fail without the change ([writing reliable tests](../CONTRIBUTING.md#writing-reliable-tests)).
- [ ] `openspec validate --all --strict` passes (`just spec`).

By submitting this pull request, I agree that my contribution is licensed under MIT OR Apache-2.0, as described in CONTRIBUTING.md.
