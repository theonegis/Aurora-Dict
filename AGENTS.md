# Project instructions

## Workflow

- Before taking action, explain the proposed solution and reasoning at a high level.
- After completing the task, summarize the tools used, their purposes, and the changes made.
- After every bug fix, run the relevant tests, create a focused Git commit, and push it to the remote GitHub branch. This applies to small fixes as well. Follow any explicit instruction to defer a commit or push.
- New features and large changes must also be saved and committed.
- Keep unrelated local changes out of the commit.
- When resolving Git conflicts, record the exact commands and parameters used.

## Desktop and mobile boundaries

- The desktop app uses GPUI; the separate mobile app continues to use Flutter.
- Preserve shared Rust core APIs and paths used by the mobile project. Keep private mobile source out of this desktop repository.

## Verification and cleanup

- Run UI checks in the background by default. Foreground window activation and system mouse or keyboard automation require the user's explicit request.
- Keep tests silent; do not play audio or video.
- After compiling, remove temporary and intermediate build files while retaining final installers and verification logs.
- Report actual checks and results clearly. Distinguish headless layout and event tests from visible-window inspection.

## Communication

- Use direct, concise Chinese and conclusions supported by verified results.
