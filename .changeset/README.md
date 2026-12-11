# Changesets

Every user-facing change adds a `.changeset/<slug>.md` file describing its SemVer bump and summary:

```bash
node scripts/changeset.mjs add --bump patch --summary "Short user-facing bullet."
```

Strict SemVer & `#185` Spotlight rules:
- `patch` (`x.y.Z`): bug fixes and polish. NO `#185` Spotlight modal.
- `minor` (`x.Y.0`): new features. MUST include a `#185` Spotlight modal (Desktop, iOS, Android).
- `major` (`X.0.0`): major milestones or architecture changes. MUST include a `#185` Spotlight modal.

Preview or apply the next lockstep version across Desktop, iOS, Android, and `CHANGELOG.md`:

```bash
pnpm changeset:status
pnpm changeset:version --dry-run
pnpm changeset:version
```
