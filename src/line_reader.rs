//! Adaptador que presenta una sola línea como si fuera un fichero completo.
//! Nunca reserva memoria: una línea de 5 MB pasa por el búfer de 64 KB del lector interno.

use std::io::{self, BufRead, Read};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEnd {
    /// Aún no se ha llegado al final de la línea.
    Open,
    /// Terminó en '\n': la línea está completa.
    Newline,
    /// Se acabó el fichero sin '\n': la línea aún se está escribiendo.
    Eof,
}

pub struct LineReader<R: BufRead> {
    inner: R,
    end: LineEnd,
    consumed: u64,
}

impl<R: BufRead> LineReader<R> {
    pub fn new(inner: R) -> Self {
        Self {
            inner,
            end: LineEnd::Open,
            consumed: 0,
        }
    }

    /// Prepara la lectura de la línea siguiente.
    pub fn begin_line(&mut self) {
        self.end = LineEnd::Open;
        self.consumed = 0;
    }

    /// Descarta lo que quede de la línea. Devuelve cómo terminó y sus bytes, '\n' incluido.
    pub fn finish_line(&mut self) -> io::Result<(LineEnd, u64)> {
        while self.end == LineEnd::Open {
            let available = self.inner.fill_buf()?;
            if available.is_empty() {
                self.end = LineEnd::Eof;
                break;
            }
            let used = match available.iter().position(|byte| *byte == b'\n') {
                Some(index) => {
                    self.end = LineEnd::Newline;
                    index + 1
                }
                None => available.len(),
            };
            self.inner.consume(used);
            self.consumed += used as u64;
        }
        Ok((self.end, self.consumed))
    }
}

impl<R: BufRead> Read for LineReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.end != LineEnd::Open || buf.is_empty() {
            return Ok(0);
        }
        let available = self.inner.fill_buf()?;
        if available.is_empty() {
            self.end = LineEnd::Eof;
            return Ok(0);
        }
        let limit = available.len().min(buf.len());
        let newline = available[..limit].iter().position(|byte| *byte == b'\n');
        let copied = newline.unwrap_or(limit);
        buf[..copied].copy_from_slice(&available[..copied]);
        let used = if newline.is_some() {
            copied + 1
        } else {
            copied
        };
        self.inner.consume(used);
        self.consumed += used as u64;
        if newline.is_some() {
            self.end = LineEnd::Newline;
        }
        Ok(copied)
    }
}
