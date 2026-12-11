//! Files from outside are untrusted: the readers of the foreign format and of the kloxy format, as the adapter drives
//! them with the whole project, never panic or hang.

mod fuzz;
