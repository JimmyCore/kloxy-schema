//! A deterministic mutation fuzzer for readers: real files are damaged in a seeded, repeatable way (flipped bytes,
//! cuts, doubled or dropped lines, huge numbers, deep nesting, invalid UTF-8) and every result is fed to the reader on
//! a thread of its own. A panic or a run over the time limit fails the test and names the case, the seed and the file
//! the input was saved to, so it can be replayed. No tooling beyond `std`.

use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

/// A small seeded generator (splitmix64): the same seed gives the same inputs on every machine.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `0..n` (0 when `n` is 0).
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as usize
        }
    }

    /// One of `items`.
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

/// Numbers that break unchecked arithmetic, as text.
const NUMBERS: &[&str] = &[
    "0",
    "-1",
    "2147483647",
    "2147483648",
    "4294967295",
    "4294967296",
    "9223372036854775807",
    "-9223372036854775808",
    "18446744073709551615",
    "18446744073709551616",
    "99999999999999999999999999",
    "1e308",
    "-1e308",
    "1e999",
    "NaN",
    "inf",
    "0.0000000001",
    "-0",
];

fn is_number_byte(b: u8) -> bool {
    b.is_ascii_digit() || matches!(b, b'-' | b'.' | b'+')
}

/// The start of every line.
fn line_starts(data: &[u8]) -> Vec<usize> {
    let mut v = vec![0];
    v.extend(data.iter().enumerate().filter(|(_, b)| **b == b'\n').map(|(i, _)| i + 1).filter(|i| *i < data.len()));
    v
}

/// One damage of `data`. Bytes before `keep` (a binary header) are touched rarely, so the file still gets past its
/// magic number most of the time.
pub fn mutate(rng: &mut Rng, data: &[u8], keep: usize) -> Vec<u8> {
    let mut out = data.to_vec();
    if out.is_empty() {
        return vec![*rng.pick(&[b'{', b'[', b'\n', 0xFF, b'0'])];
    }
    // a position past the kept header, in rare cases inside it
    let at = |rng: &mut Rng, len: usize| -> usize {
        if len <= keep || rng.below(40) == 0 {
            rng.below(len.max(1))
        } else {
            keep + rng.below(len - keep)
        }
    };
    match rng.below(14) {
        // flip a byte
        0 => {
            let i = at(rng, out.len());
            out[i] ^= 1 << rng.below(8);
        }
        // set a byte
        1 => {
            let i = at(rng, out.len());
            out[i] = rng.next_u64() as u8;
        }
        // cut the end
        2 => {
            let i = at(rng, out.len());
            out.truncate(i);
        }
        // drop a line
        3 => {
            let starts = line_starts(&out);
            let k = rng.below(starts.len());
            let end = starts.get(k + 1).copied().unwrap_or(out.len());
            out.drain(starts[k]..end);
        }
        // double a line, several times
        4 => {
            let starts = line_starts(&out);
            let k = rng.below(starts.len());
            let end = starts.get(k + 1).copied().unwrap_or(out.len());
            let line = out[starts[k]..end].to_vec();
            let n = 1 + rng.below(50);
            let mut ins = Vec::new();
            for _ in 0..n {
                ins.extend_from_slice(&line);
            }
            out.splice(end..end, ins);
        }
        // swap two lines
        5 => {
            let starts = line_starts(&out);
            let (a, b) = (rng.below(starts.len()), rng.below(starts.len()));
            let span = |k: usize| (starts[k], starts.get(k + 1).copied().unwrap_or(out.len()));
            let ((a0, a1), (b0, b1)) = (span(a), span(b));
            if a1 <= b0 {
                let (la, lb) = (out[a0..a1].to_vec(), out[b0..b1].to_vec());
                let mut res = out[..a0].to_vec();
                res.extend_from_slice(&lb);
                res.extend_from_slice(&out[a1..b0]);
                res.extend_from_slice(&la);
                res.extend_from_slice(&out[b1..]);
                out = res;
            }
        }
        // a number replaced by a hostile one
        6 | 7 => {
            let numbers: Vec<usize> = (0..out.len()).filter(|i| out[*i].is_ascii_digit() && (*i == 0 || !is_number_byte(out[*i - 1]))).collect();
            if let Some(&s) = numbers.get(rng.below(numbers.len().max(1))) {
                let mut e = s;
                while e < out.len() && is_number_byte(out[e]) {
                    e += 1;
                }
                out.splice(s..e, rng.pick(NUMBERS).bytes());
            }
        }
        // random bytes inserted
        8 => {
            let i = at(rng, out.len());
            let n = 1 + rng.below(16);
            let ins: Vec<u8> = (0..n).map(|_| rng.next_u64() as u8).collect();
            out.splice(i..i, ins);
        }
        // invalid UTF-8 inserted
        9 => {
            let i = at(rng, out.len());
            out.splice(i..i, rng.pick(&[&[0xFFu8, 0xFE][..], &[0xC0, 0x80], &[0xED, 0xA0, 0x80], &[0xF8, 0x88, 0x80, 0x80, 0x80]]).iter().copied());
        }
        // a line grown very long
        10 => {
            let i = at(rng, out.len());
            let n = 1000 + rng.below(100_000);
            let fill = *rng.pick(b"a9 -");
            out.splice(i..i, std::iter::repeat_n(fill, n));
        }
        // deep nesting
        11 => {
            let i = at(rng, out.len());
            let n = 100 + rng.below(20_000);
            let opens: [&[u8]; 5] = [b"[", b"{\"a\":", b"(", b"Obj Symb\n", b"SECTION\n"];
            let open = *rng.pick(&opens);
            let ins: Vec<u8> = open.iter().copied().cycle().take(open.len() * n).collect();
            out.splice(i..i, ins);
        }
        // a stretch cut out
        12 => {
            let a = at(rng, out.len());
            let b = (a + 1 + rng.below(200)).min(out.len());
            out.drain(a..b);
        }
        // a stretch copied somewhere else
        _ => {
            let a = at(rng, out.len());
            let b = (a + 1 + rng.below(2000)).min(out.len());
            let piece = out[a..b].to_vec();
            let i = at(rng, out.len());
            out.splice(i..i, piece);
        }
    }
    out
}

/// A reader under test.
pub type Reader = Arc<dyn Fn(&[u8]) + Send + Sync>;

/// What a run of `cases` inputs found.
#[derive(Default)]
pub struct Found {
    /// case number, what went wrong, file the input was saved to
    pub failures: Vec<(usize, String, std::path::PathBuf)>,
}

/// Runs `reader` on thread of its own for `input`: `Err` with the panic text, or `Err("hang")` after `limit`.
pub fn run_once(reader: &Reader, input: &[u8], limit: Duration) -> Result<(), String> {
    let (tx, rx) = mpsc::channel();
    let (reader, input) = (reader.clone(), input.to_vec());
    // a roomy stack: a reader that recurses deeply must fail by its own limit, not by ours
    let spawned = std::thread::Builder::new().stack_size(16 << 20).spawn(move || {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| reader(&input)));
        let _ = tx.send(r.map_err(|e| e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "panic".into())));
    });
    if let Err(e) = spawned {
        return Err(format!("thread: {e}"));
    }
    match rx.recv_timeout(limit) {
        Ok(r) => r,
        Err(_) => Err(format!("no result after {} ms (hang)", limit.as_millis())),
    }
}

/// Feeds `reader` first each of `seeds` unchanged, then `cases` mutations of them (one to three damages each), from
/// `seed`. `keep` bytes at the start of a file are rarely touched. Every failure is saved to the temp folder.
pub fn run(name: &str, seeds: &[Vec<u8>], keep: usize, cases: usize, seed: u64, limit: Duration, reader: impl Fn(&[u8]) + Send + Sync + 'static) -> Found {
    let reader: Reader = Arc::new(reader);
    let mut rng = Rng::new(seed);
    let mut failures = Vec::new();
    let save = |n: usize, input: &[u8]| {
        let dir = std::env::temp_dir().join("kxfuzz");
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join(format!("{name}-{seed}-{n}.bin"));
        let _ = std::fs::write(&p, input);
        p
    };
    for (n, s) in seeds.iter().enumerate() {
        if let Err(e) = run_once(&reader, s, limit) {
            failures.push((n, format!("{name}: unchanged seed file {n}: {e}"), save(n, s)));
        }
    }
    for n in 0..cases {
        let mut input = rng.pick(seeds).clone();
        for _ in 0..1 + rng.below(3) {
            input = mutate(&mut rng, &input, keep);
        }
        if let Err(e) = run_once(&reader, &input, limit) {
            failures.push((n, format!("{name}: {e}"), save(n, &input)));
        }
    }
    Found { failures }
}

impl Found {
    /// Adds the findings of another run, so a long test runs every reader before it fails.
    pub fn merge(&mut self, other: Found) {
        self.failures.extend(other.failures);
    }

    /// Fails the test with the first findings: the case, what happened, the saved input.
    pub fn assert_none(&self, name: &str, seed: u64) {
        let text: Vec<String> = self.failures.iter().take(8).map(|(n, e, p)| format!("  case {n}: {e}\n    input: {}", p.display())).collect();
        assert!(self.failures.is_empty(), "{name} (seed {seed}): {} of the inputs broke the reader:\n{}", self.failures.len(), text.join("\n"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_damage() {
        let data = b"Obj Line\nline 1 2 3 4\nEnd\n".to_vec();
        let a: Vec<Vec<u8>> = (0..20).map(|i| mutate(&mut Rng::new(i), &data, 0)).collect();
        let b: Vec<Vec<u8>> = (0..20).map(|i| mutate(&mut Rng::new(i), &data, 0)).collect();
        assert_eq!(a, b);
        assert!(a.iter().any(|m| *m != data));
    }

    #[test]
    fn a_panic_and_a_hang_are_found_and_a_sound_reader_passes() {
        let seeds = vec![b"abc".to_vec()];
        let ok = run("kxtest-ok", &seeds, 0, 20, 1, Duration::from_secs(5), |d| {
            let _ = d.len();
        });
        assert!(ok.failures.is_empty());
        let bad = run("kxtest-panic", &seeds, 0, 5, 1, Duration::from_secs(5), |_| panic!("boom"));
        assert_eq!(bad.failures.len(), 6);
        assert!(bad.failures[0].1.contains("boom"));
        let mut all = Found::default();
        all.merge(bad);
        all.merge(ok);
        assert_eq!(all.failures.len(), 6);
        let hang = run_once(&(Arc::new(|_: &[u8]| std::thread::sleep(Duration::from_secs(3))) as Reader), b"x", Duration::from_millis(100));
        assert!(hang.unwrap_err().contains("hang"));
    }
}
