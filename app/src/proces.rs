pub fn pidinfo<T: Copy>(pid: u32, soort: i32) -> Option<T> {
    let mut uit = std::mem::MaybeUninit::<T>::zeroed();
    let maat = size_of::<T>() as i32;
    let gelezen = unsafe { libc::proc_pidinfo(pid.try_into().ok()?, soort, 0, uit.as_mut_ptr().cast(), maat) };
    (gelezen == maat).then(|| unsafe { uit.assume_init() })
}

pub fn info(pid: u32) -> Option<libc::proc_bsdinfo> {
    pidinfo(pid, libc::PROC_PIDTBSDINFO)
}
