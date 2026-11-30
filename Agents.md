# Agent Instructions

## Mandatory workflow

1. Before making any code or design change, read [design.md](./design.md) completely.
2. Use the requirements, colors, typography, layout, components, and interaction rules in `design.md` as the source of truth.
3. Do not mark a task as finished immediately after editing. Re-read `design.md` and verify the implementation against it.

## File and folder organization

- Group files by purpose rather than placing unrelated files together.
- Use focused folders for components, features, hooks, services, types, utilities, and assets when those files are added.
- Keep a component and its feature-specific styles, helpers, or tests together inside its feature folder.
- Shared code used across multiple features belongs in a shared or common folder instead of one feature folder.
- Give files and folders clear purpose-based names; do not create catch-all folders such as `misc` or `general`.
- Move or split a file when it starts serving multiple unrelated purposes.

## Code comments

- Add a small comment immediately above every exported function or component describing its use case.
- Prefer a short JSDoc-style comment, for example:

  ```tsx
  // Renders the nearby-device card and its connection state.
  export function DeviceCard() {
    // ...
  }
  ```

- Keep comments purpose-focused and avoid restating code that is already obvious.
- Add an inline comment only when a non-obvious rule or design decision needs clarification.

## Completion checklist

Before reporting a change as complete, confirm that:

- [ ] `design.md` was read before the change.
- [ ] The implementation follows the documented brand colors and visual states.
- [ ] The implementation uses the documented typography and spacing rules.
- [ ] The implementation preserves the requested component structure and interaction behavior.
- [ ] Files are organized into purpose-specific folders and mixed-purpose files are avoided.
- [ ] Exported functions and components have short use-case comments above them.
- [ ] Light and dark styles remain consistent with the design.
- [ ] Responsive, touch-target, empty-state, progress, success, warning, and error states are covered where relevant.
- [ ] The relevant build, type-check, or test command passes.
- [ ] The design requirements were rechecked after the change.

If any checklist item cannot be verified, clearly state what remains incomplete instead of marking the task finished.