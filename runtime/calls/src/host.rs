//! Java's side: a library that makes the real calls of JNI for the app, and gives Java's native
//! methods functions that call the app.
#![deny(unsafe_op_in_unsafe_fn)]

mod java;
#[allow(dead_code)] // Each side uses a part.
mod link;
