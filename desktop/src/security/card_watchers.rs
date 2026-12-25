use super::*;

pub(super) const WATCHER_RETRY_DELAY: Duration = Duration::from_secs(2);

impl PassApp {
    pub(crate) fn start_card_watcher(&mut self) {
        let gpg_parent = self
            .state
            .gpg
            .parent()
            .unwrap_or_else(|| std::path::Path::new("/usr/bin"));
        let sibling = gpg_parent.join("gpg-connect-agent");
        let executable = if sibling.is_file() {
            sibling
        } else {
            PathBuf::from("gpg-connect-agent")
        };
        let Ok(mut child) = Command::new(executable)
            // stdout is a pipe, so the helper otherwise buffers device events
            // indefinitely while this long-running command waits for changes.
            .arg("--unbuffered")
            // gpg-agent recognizes this exact uppercase spelling and routes it to
            // a dedicated connection. Lowercase bypasses that special case and
            // leaves the watch on the ordinary smartcard command connection.
            .arg("SCD DEVINFO --watch")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            self.state.gpg_card_watcher.supported = Some(false);
            self.state.gpg_card_watcher.retry_at = Some(Instant::now() + WATCHER_RETRY_DELAY);
            return;
        };
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            self.state.gpg_card_watcher.supported = Some(false);
            self.state.gpg_card_watcher.retry_at = Some(Instant::now() + WATCHER_RETRY_DELAY);
            return;
        };

        let child = Arc::new(Mutex::new(child));
        let thread_child = child.clone();
        let (sender, events) = mpsc::channel();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            let mut ready = false;
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => {
                        let _ = sender.send(CardWatchEvent::Failed);
                        break;
                    }
                    Ok(_) => {
                        if (line.contains("DEVINFO_START") || line.contains("DEVINFO_END"))
                            && !ready
                        {
                            ready = true;
                            let _ = sender.send(CardWatchEvent::Ready);
                        }
                        if line.contains("DEVINFO_STATUS") {
                            ready = true;
                            let _ = sender.send(CardWatchEvent::Ready);
                            let present = card_presence_from_watcher_line(&line);
                            let _ = sender.send(CardWatchEvent::Status(present));
                        }
                        if line.starts_with("ERR ") {
                            let code = line
                                .split_whitespace()
                                .nth(1)
                                .and_then(|value| value.parse::<u32>().ok());
                            trace!("watcher.error kind=gpg code={code:?}");
                            let _ = sender.send(CardWatchEvent::Failed);
                            break;
                        }
                    }
                }
            }
            if let Ok(mut child) = thread_child.lock() {
                // Stop the helper before waiting, including when it returned an
                // Assuan error but has not exited yet.
                let _ = child.kill();
                let _ = child.wait();
            }
        });
        self.state.gpg_card_watcher.watcher = Some(CardWatcher { child, events });
        self.state.gpg_card_watcher.retry_at = None;
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn start_usb_card_watcher(&mut self, cx: &mut Context<Self>) {
        let Ok(mut child) = Command::new("udevadm")
            .args(["monitor", "--udev", "--property", "--subsystem-match=usb"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            self.state.yubikey_usb_watcher.retry_at = Some(Instant::now() + WATCHER_RETRY_DELAY);
            return;
        };
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            self.state.yubikey_usb_watcher.retry_at = Some(Instant::now() + WATCHER_RETRY_DELAY);
            return;
        };

        let child = Arc::new(Mutex::new(child));
        let thread_child = child.clone();
        let (sender, events) = mpsc::channel();
        let wake = self.wake.clone();
        let mut known_devices = connected_yubikey_usb_paths();
        self.apply_yubikey_usb_devices(known_devices.clone(), cx);

        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            let mut event = Vec::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => {
                        if sender.send(UsbCardEvent::Failed).is_ok() {
                            let _ = wake.try_send(());
                        }
                        break;
                    }
                    Ok(_) if line.trim().is_empty() => {
                        if update_yubikey_usb_presence(&event, &mut known_devices).is_some() {
                            let _ = sender.send(UsbCardEvent::Devices(known_devices.clone()));
                            let _ = wake.try_send(());
                        }
                        event.clear();
                    }
                    Ok(_) => event.push(line.trim_end().to_owned()),
                }
            }
            if let Ok(mut child) = thread_child.lock() {
                let _ = child.kill();
                let _ = child.wait();
            }
        });
        self.state.yubikey_usb_watcher.watcher = Some(UsbCardWatcher { child, events });
        self.state.yubikey_usb_watcher.retry_at = None;
    }

    #[cfg(not(target_os = "linux"))]
    pub(crate) fn start_usb_card_watcher(&mut self, _cx: &mut Context<Self>) {}
}

fn card_presence_from_watcher_line(line: &str) -> Option<bool> {
    line.split_whitespace()
        .skip_while(|word| *word != "DEVINFO_STATUS")
        .nth(1)
        .and_then(|status| match status {
            "new" => Some(true),
            "removal" => Some(false),
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use super::card_presence_from_watcher_line;

    #[test]
    fn gpg_watcher_reports_single_card_insertion_and_removal() {
        assert_eq!(
            card_presence_from_watcher_line("SCD DEVINFO_STATUS new"),
            Some(true)
        );
        assert_eq!(
            card_presence_from_watcher_line("SCD DEVINFO_STATUS removal"),
            Some(false)
        );
        assert_eq!(
            card_presence_from_watcher_line("SCD DEVINFO_STATUS unknown"),
            None
        );
    }
}
