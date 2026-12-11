//! Files from outside are untrusted: the readers refuse what is over a limit and never panic, hang or run out of memory.

mod fuzz;
mod limits;
