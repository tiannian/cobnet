# Repository instructions

## Commit and push completed work

After every coding task that changes files, run the relevant checks, commit
the task's changes with an English commit message, and push the current branch
to the same branch on `origin` before replying. Do this automatically unless
the user explicitly requests otherwise.

Keep unrelated changes out of the commit. Verify the remote branch contains
the commit and report its hash. If the push fails, report the blocker and
the local commit hash.

## Test files and directories

Keep all files and directories created by tests under the workspace's
`target/` directory. This includes databases, temporary files, and logs.
Configure these paths explicitly when defaults would write elsewhere.
