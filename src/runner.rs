//! Interactive execution of an AT# program.
//!
//! The whole pipeline (lex, parse, check, run) lives on a worker thread. Output
//! is streamed back over a channel, and when the program reads input the
//! worker blocks until the UI sends a line.

use std::io::{BufReader, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;

use atsharp::checker::Checker;
use atsharp::interpreter::Interpreter;
use atsharp::lexer::Lexer;
use atsharp::parser::Parser;

use crate::reports;

enum Event {
    Output(String),
    NeedInput,
    Error(String),
    Done(bool),
}

/// One execution of a program, owned by the UI.
pub struct Session {
    rx: Receiver<Event>,
    input_tx: Sender<String>,
    cancel: Arc<AtomicBool>,

    pub stdout: String,
    pub stderr: String,
    pub success: bool,
    pub finished: bool,
    /// The program is blocked on a read and waiting for the user.
    pub waiting: bool,
    /// Set when input is requested so the UI can focus the input once.
    pub focus_input: bool,
    /// Text being typed in answer to the current read.
    pub input: String,
}

impl Session {
    pub fn start(source: String, filename: String) -> Self {
        let (ev_tx, rx) = mpsc::channel();
        let (input_tx, input_rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));

        let worker_cancel = Arc::clone(&cancel);
        std::thread::spawn(move || execute(source, filename, ev_tx, input_rx, worker_cancel));

        Self {
            rx,
            input_tx,
            cancel,
            stdout: String::new(),
            stderr: String::new(),
            success: false,
            finished: false,
            waiting: false,
            focus_input: false,
            input: String::new(),
        }
    }

    pub fn running(&self) -> bool {
        !self.finished
    }

    pub fn failed(&self) -> bool {
        self.finished && !self.success
    }

    /// Drain pending events. Returns true on the call that sees the end of the run.
    pub fn poll(&mut self) -> bool {
        if self.finished {
            return false;
        }
        loop {
            match self.rx.try_recv() {
                Ok(Event::Output(s)) => self.stdout.push_str(&s),
                Ok(Event::NeedInput) => {
                    self.waiting = true;
                    self.focus_input = true;
                }
                Ok(Event::Error(e)) => {
                    if !self.stderr.is_empty() {
                        self.stderr.push('\n');
                    }
                    self.stderr.push_str(&e);
                }
                Ok(Event::Done(ok)) => return self.finish(ok),
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => {
                    // The worker died without reporting (a panic in the interpreter).
                    self.stderr
                        .push_str("erreur interne : l'exécution s'est arrêtée brutalement");
                    return self.finish(false);
                }
            }
        }
    }

    fn finish(&mut self, ok: bool) -> bool {
        self.finished = true;
        self.success = ok;
        self.waiting = false;
        true
    }

    /// Send the typed line to the program, echoing it in the output.
    pub fn submit_input(&mut self) {
        if !self.waiting {
            return;
        }
        let line = std::mem::take(&mut self.input);
        self.stdout.push_str(&line);
        self.stdout.push('\n');
        self.waiting = false;
        let _ = self.input_tx.send(line);
    }

    /// Abandon the run. A program stuck in a computation loop cannot be killed;
    /// its thread is left to finish on its own, but its output is ignored.
    pub fn stop(&mut self) {
        if self.finished {
            return;
        }
        self.cancel.store(true, Ordering::Relaxed);
        if !self.stderr.is_empty() {
            self.stderr.push('\n');
        }
        self.stderr.push_str("Exécution interrompue.");
        self.finish(false);
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Unblocks a pending read and makes further writes fail.
        self.cancel.store(true, Ordering::Relaxed);
    }
}

// ---------- worker side ----------

struct ChannelWriter {
    tx: Sender<Event>,
    cancel: Arc<AtomicBool>,
    /// Bytes of an incomplete UTF-8 sequence carried to the next write.
    pending: Vec<u8>,
}

impl Write for ChannelWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(std::io::ErrorKind::BrokenPipe.into());
        }
        self.pending.extend_from_slice(buf);
        let valid = match std::str::from_utf8(&self.pending) {
            Ok(_) => self.pending.len(),
            Err(e) if e.error_len().is_none() => e.valid_up_to(), // cut mid-character
            Err(_) => self.pending.len(),                         // invalid: lossy below
        };
        if valid > 0 {
            let text = String::from_utf8_lossy(&self.pending[..valid]).into_owned();
            self.pending.drain(..valid);
            self.tx
                .send(Event::Output(text))
                .map_err(|_| std::io::Error::from(std::io::ErrorKind::BrokenPipe))?;
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct ChannelReader {
    tx: Sender<Event>,
    input_rx: Receiver<String>,
    cancel: Arc<AtomicBool>,
    line: Vec<u8>,
    pos: usize,
}

impl Read for ChannelReader {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.pos >= self.line.len() {
            if self.cancel.load(Ordering::Relaxed) || self.tx.send(Event::NeedInput).is_err() {
                return Ok(0);
            }
            // Blocks until the user answers; EOF if the session is dropped.
            match self.input_rx.recv() {
                Ok(mut s) => {
                    s.push('\n');
                    self.line = s.into_bytes();
                    self.pos = 0;
                }
                Err(_) => return Ok(0),
            }
        }
        let n = out.len().min(self.line.len() - self.pos);
        out[..n].copy_from_slice(&self.line[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

fn execute(
    source: String,
    filename: String,
    tx: Sender<Event>,
    input_rx: Receiver<String>,
    cancel: Arc<AtomicBool>,
) {
    let fail = |msg: String| {
        let _ = tx.send(Event::Error(msg));
        let _ = tx.send(Event::Done(false));
    };

    // --- Lex ---
    let tokens = match Lexer::new(&source).tokenize() {
        Ok(t) => t,
        Err(errors) => {
            return fail(reports::lex_errors(&source, &filename, &errors));
        }
    };

    // --- Parse ---
    let program = match Parser::new(tokens).parse() {
        Ok(p) => p,
        Err(e) => return fail(reports::parse_error(&source, &filename, &e)),
    };

    // --- Check ---
    let errors = Checker::new().check(&program);
    if !errors.is_empty() {
        return fail(reports::semantic_errors(&source, &filename, &errors));
    }

    // --- Run ---
    let reader = ChannelReader {
        tx: tx.clone(),
        input_rx,
        cancel: Arc::clone(&cancel),
        line: Vec::new(),
        pos: 0,
    };
    let writer = ChannelWriter {
        tx: tx.clone(),
        cancel,
        pending: Vec::new(),
    };

    let mut interp = Interpreter::with_io(Box::new(BufReader::new(reader)), Box::new(writer));
    match interp.run(&program) {
        Ok(()) => {
            let _ = tx.send(Event::Done(true));
        }
        Err(e) => fail(reports::runtime_error(&source, &filename, &e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ansi;
    use crate::tab::SAMPLE_CODE;
    use std::time::{Duration, Instant};

    /// Drive a session to completion, answering each read with the next input.
    fn run(source: &str, inputs: &[&str]) -> Session {
        let mut session = Session::start(source.to_string(), "test.algo".to_string());
        let mut inputs = inputs.iter();
        let deadline = Instant::now() + Duration::from_secs(10);
        while !session.finished {
            assert!(
                Instant::now() < deadline,
                "program did not finish: {}",
                session.stdout
            );
            session.poll();
            if session.waiting {
                session.input = inputs
                    .next()
                    .expect("program asked for more input")
                    .to_string();
                session.submit_input();
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        session
    }

    /// Error reports contain colour codes; compare on the visible text.
    fn plain(text: &str) -> String {
        ansi::layout_job(text, egui::FontId::monospace(12.0), egui::Color32::WHITE).text
    }

    const PROGRAM: &str = "ALGORITHME Test\nVARIABLE\n    a : Entier\nDEBUT\n";

    #[test]
    fn sample_program_prompts_then_prints() {
        let s = run(SAMPLE_CODE, &["2"]);
        assert!(s.success, "stderr: {}", s.stderr);
        assert!(s.stdout.contains("Saisir la valeur du rayon"));
        assert!(s.stdout.contains("12.56"), "stdout: {}", s.stdout);
        assert!(s.stderr.is_empty());
    }

    #[test]
    fn the_typed_answer_is_echoed_in_the_output() {
        let s = run(SAMPLE_CODE, &["2"]);
        assert!(s.stdout.contains("\n2\n"), "stdout: {:?}", s.stdout);
    }

    #[test]
    fn semantic_error_is_reported_with_code_file_and_position() {
        let src = format!("{PROGRAM}    y <- 5\nFIN Test\n");
        let s = run(&src, &[]);
        assert!(s.failed());
        assert!(s.stdout.is_empty());
        let text = plain(&s.stderr);
        for needle in ["1 erreur sémantique", "S001", "test.algo:5:5", "y <- 5"] {
            assert!(text.contains(needle), "missing {needle:?} in:\n{text}");
        }
    }

    #[test]
    fn syntax_error_is_reported_with_code_and_position() {
        let src = format!("{PROGRAM}    a <- \nFIN Test\n");
        let s = run(&src, &[]);
        assert!(s.failed());
        let text = plain(&s.stderr);
        assert!(
            text.contains("P001") && text.contains("erreur syntaxique"),
            "{text}"
        );
        assert!(text.contains("test.algo:5:"), "{text}");
    }

    #[test]
    fn runtime_error_keeps_the_output_produced_before_it() {
        let src = format!("{PROGRAM}    ECRIRE(\"avant\")\n    a <- 10 div 0\nFIN Test\n");
        let s = run(&src, &[]);
        assert!(s.failed());
        assert!(s.stdout.contains("avant"));
        let text = plain(&s.stderr);
        assert!(
            text.contains("R001") && text.contains("division par zéro"),
            "{text}"
        );
    }

    #[test]
    fn stop_ends_a_run_that_is_waiting_for_input() {
        let mut s = Session::start(SAMPLE_CODE.to_string(), "test.algo".to_string());
        let deadline = Instant::now() + Duration::from_secs(10);
        while !s.waiting {
            assert!(Instant::now() < deadline, "never asked for input");
            s.poll();
            std::thread::sleep(Duration::from_millis(2));
        }
        s.stop();
        assert!(s.failed() && !s.waiting);
        assert!(s.stderr.contains("interrompue"));
        // Later events from the abandoned worker must not revive the session.
        s.poll();
        assert!(s.finished);
    }

    #[test]
    fn dropping_a_waiting_session_does_not_hang() {
        let mut s = Session::start(SAMPLE_CODE.to_string(), "test.algo".to_string());
        while !s.waiting {
            s.poll();
            std::thread::sleep(Duration::from_millis(2));
        }
        drop(s); // the worker is blocked in a read and must be released
    }
}
