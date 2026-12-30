# 0001 Keep the desktop editor in Rust

**Status** Accepted

## Context

The Linux editor already uses winit, wgpu and Typst. Navigation has to
work before a new frame arrives, including for a headless client. A page
can be much more expensive to typeset than the interface around it.

## Decision

Use the Grondwet desktop rules in the existing renderer. Keep the palette,
fonts, dimensions and timings in `ui/tokens.rs`. Use Typst for text and
cached masks for shadows. Resolve keys and the destination layout first.
Sample transitions against an explicit time in the live window. The
headless scene exposes the finished layout immediately.

## Consequences

The layer can move a sheet without typesetting it again. The event loop
can sleep after a transition. The renderer owns hit testing and reduced
motion support. Focus and clipping need tests at fractional scale.
The blur falloff approximates a Gaussian, so a browser rendering of the
same shadow values can differ slightly at the edge.
