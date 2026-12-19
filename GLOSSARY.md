# devsetup

The terms this project uses in its code, its output and its documentation.

## Language

**Step**:
One tool, or a group of tools that belong together, that devsetup installs, updates and configures as a unit. A step has an id for `--only` and `--skip`.
_Avoid_: task, module

**Run**:
Working through the selected steps in order, once.
_Avoid_: job, session

**Dry run**:
A run that reports what it would do and changes nothing.
_Avoid_: simulation, preview

**Check**:
A dry run of all steps for the interactive screen, so it can show what each step would do before you choose.
_Avoid_: scan

**Record**:
The outcome of one tool in a run: its status, version and a short detail. A step can have several records.
_Avoid_: result, entry

**Event**:
Something a run reports while it works: a step that starts, a line of output or a record.
_Avoid_: message, notification

**Track**:
Which releases a step follows: the stable ones, or prereleases too. Each step that offers prereleases has its own.
_Avoid_: channel (that is a .NET major version), release type
