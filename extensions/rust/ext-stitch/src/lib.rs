//! `ext-stitch`, Tetera's stitching as an extension, `org.tetera.stitch` (P3.02e): the
//! workflow `stitch.mosaic`, from the library [`stitching`] (P3.09b).
//!
//! The code is the library's, so that other first-party extensions can link it too, as the
//! histo scan does: each extension's library exports `tetera_extension`, and two of those
//! don't link into one (ADR-0034).

#![forbid(unsafe_code)]

tetera_ext_sdk::export!(workflows: [stitching::Mosaic]);
