# Accessibility

We want Synapse to be usable by as many people as possible. This page describes the current state and is not a claim of conformance with any standard.

## Current state
- Light and dark themes.
- Queue status is written as text, not shown by color alone.
- Icon buttons have tooltips.
- The interface uses egui/eframe, which includes AccessKit support.

## Known limitations
- Screen readers and keyboard-only use have not been systematically tested.
- Some custom-drawn controls may not expose a readable name.
- Reordering by drag and drop needs a pointer.
- The interface is currently available in Portuguese only.

## Reporting a barrier
[Open an issue](https://github.com/DuanLeeDom/Synapse-Rust/issues) with your operating system, assistive technology, what you tried and what happened. Accessibility barriers are treated as bugs.
