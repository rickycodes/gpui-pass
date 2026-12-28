use super::*;

pub(super) fn wait_for_child(
    child: Child,
    timeout: Duration,
) -> io::Result<std::process::ExitStatus> {
    let mut child = ChildGuard(child);
    let started = Instant::now();
    loop {
        if started.elapsed() >= timeout {
            return Err(io::ErrorKind::TimedOut.into());
        }
        if let Some(status) = child.0.try_wait()? {
            return Ok(status);
        }
        thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(unix)]
pub(super) fn collect_gpg_output(
    child: Child,
    input: &[u8],
    timeout: Duration,
    output_limit: usize,
    cancel: Option<&Cancellation>,
) -> io::Result<std::process::Output> {
    use rustix::fs::{OFlags, fcntl_setfl};

    let mut child = ChildGuard(child);
    let mut stdin = child.0.stdin.take();
    if let Some(pipe) = &stdin {
        fcntl_setfl(pipe, OFlags::NONBLOCK).map_err(io::Error::from)?;
    } else if !input.is_empty() {
        return Err(io::Error::other("missing GnuPG stdin"));
    }
    let mut stdout = child
        .0
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("missing GnuPG stdout"))?;
    fcntl_setfl(&stdout, OFlags::NONBLOCK).map_err(io::Error::from)?;

    let started = Instant::now();
    let mut written = 0;
    let mut output = Vec::new();
    let mut eof = false;
    loop {
        if cancel.is_some_and(Cancellation::is_cancelled) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        if started.elapsed() >= timeout {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let mut progress = false;
        if let Some(pipe) = stdin.as_mut() {
            if written < input.len() {
                let end = input.len().min(written + 8192);
                match pipe.write(&input[written..end]) {
                    Ok(0) => return Err(io::Error::new(io::ErrorKind::WriteZero, "GnuPG stdin")),
                    Ok(count) => {
                        written += count;
                        progress = true;
                    }
                    Err(error)
                        if matches!(
                            error.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                        ) => {}
                    Err(error) => return Err(error),
                }
            }
            if written == input.len() {
                stdin = None;
            }
        }
        if !eof {
            let mut chunk = [0; 8192];
            match stdout.read(&mut chunk) {
                Ok(0) => eof = true,
                Ok(count) => {
                    if output.len().saturating_add(count) > output_limit {
                        return Err(io::ErrorKind::InvalidData.into());
                    }
                    output.extend_from_slice(&chunk[..count]);
                    progress = true;
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) => {}
                Err(error) => return Err(error),
            }
        }
        if let Some(status) = child.0.try_wait()? {
            if eof && stdin.is_none() {
                return Ok(std::process::Output {
                    status,
                    stdout: output,
                    stderr: Vec::new(),
                });
            }
        }
        if !progress {
            thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(not(unix))]
pub(super) fn collect_gpg_output(
    child: Child,
    _: &[u8],
    _: Duration,
    _: usize,
    _: Option<&Cancellation>,
) -> io::Result<std::process::Output> {
    let _child = ChildGuard(child);
    Err(io::ErrorKind::Unsupported.into())
}
