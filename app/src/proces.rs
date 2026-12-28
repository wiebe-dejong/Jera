use std::{
    io::{self, Read},
    process::{Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};

pub fn pidinfo<T: Copy>(pid: u32, soort: i32) -> Option<T> {
    let mut uit = std::mem::MaybeUninit::<T>::zeroed();
    let maat = size_of::<T>() as i32;
    let gelezen = unsafe { libc::proc_pidinfo(pid.try_into().ok()?, soort, 0, uit.as_mut_ptr().cast(), maat) };
    (gelezen == maat).then(|| unsafe { uit.assume_init() })
}

pub fn info(pid: u32) -> Option<libc::proc_bsdinfo> {
    pidinfo(pid, libc::PROC_PIDTBSDINFO)
}

pub fn uitvoer(commando: &mut Command, wacht: Duration) -> io::Result<(ExitStatus, String)> {
    let geen_antwoord = || io::Error::new(io::ErrorKind::TimedOut, "geen antwoord");
    let mut kind = commando.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let mut pijp = kind.stdout.take().ok_or_else(geen_antwoord)?;
    let (stuur, krijg) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut tekst = Vec::new();
        let _ = pijp.read_to_end(&mut tekst);
        let _ = stuur.send(tekst);
    });
    let begin = Instant::now();
    let status = loop {
        match kind.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if begin.elapsed() < wacht => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = kind.kill();
                let _ = kind.wait();
                return Err(geen_antwoord());
            }
        }
    };
    let tekst = krijg.recv_timeout(Duration::from_secs(1)).map_err(|_| geen_antwoord())?;
    Ok((status, String::from_utf8_lossy(&tekst).into_owned()))
}
